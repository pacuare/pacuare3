//! Resolves and relays the embedded notebook iframe (`/notebook/app/*`).
//!
//! Why proxy through our own origin instead of linking straight at the
//! space container's address: marimo authenticates with a `SameSite=Lax`
//! session cookie, but a cross-site iframe never sends that cookie on
//! anything after the first navigation (WebSocket handshake, API calls) --
//! browsers compute SameSite eligibility from the whole frame ancestry, not
//! just the immediate document. Every one of those requests then looks
//! unauthenticated, marimo redirects to its login page, and that page sets
//! `X-Frame-Options: DENY`, so the iframe goes blank. Serving the notebook
//! from our own origin makes the cookie first party again, and injecting a
//! Bearer token server-side means we never depend on that cookie in the
//! first place.
//!
//! The target is re-derived from the signed-in user's own ready space on
//! every request (re-checking `app_authorized_users` via the caller), and our
//! own cookies are never forwarded upstream: the space runs the user's own
//! arbitrary notebook code, and our httpOnly cookie is still readable by
//! the server process it is sent to.

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::models::{Space, SpaceStatus};
use crate::services::auth::AppUser;

pub const NOTEBOOK_PROXY_PREFIX: &str = "/notebook/app";

pub fn is_notebook_proxy_path(pathname: &str) -> bool {
    pathname == NOTEBOOK_PROXY_PREFIX || pathname.starts_with(&format!("{NOTEBOOK_PROXY_PREFIX}/"))
}

/// The upstream path + query for a proxied request: the part after the
/// proxy prefix (or `/`), with the query string appended.
pub fn upstream_path_for(pathname: &str, search: &str) -> String {
    let rest = pathname.strip_prefix(NOTEBOOK_PROXY_PREFIX).unwrap_or(pathname);
    let rest = if rest.is_empty() { "/" } else { rest };
    format!("{rest}{search}")
}

/// Path + query to dial upstream for a raw WebSocket upgrade.
pub fn upstream_ws_path(request_target: &str) -> String {
    let (pathname, search) = match request_target.split_once('?') {
        Some((pathname, query)) => (pathname, format!("?{query}")),
        None => (request_target, String::new()),
    };
    upstream_path_for(pathname, &search)
}

#[derive(Debug, Clone)]
pub struct NotebookTarget {
    pub url: String,
    pub token: String,
}

/// Resolves the current user's own ready space, or `None` if there isn't
/// one.
pub async fn resolve_notebook_target(user: &AppUser) -> laravel::Result<Option<NotebookTarget>> {
    let Some(space): Option<Space> = Space::first_where(Space::owner_id.eq(user.id)).await? else {
        return Ok(None);
    };

    if space.status != SpaceStatus::Ready {
        return Ok(None);
    }
    let (Some(url), Some(token)) = (space.notebook_url, space.notebook_token) else {
        return Ok(None);
    };

    Ok(Some(NotebookTarget { url, token }))
}

/// Splits a stored space URL (`http://172.19.0.5:8080`) into host and port.
pub fn upstream_host_port(url: &str) -> Option<(String, u16)> {
    let authority = url.split("://").nth(1).unwrap_or(url);
    let authority = authority.split('/').next()?;
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, 80),
    };
    Some((host.to_owned(), port))
}

/// Encodes one client-to-server WebSocket frame: masked, as RFC 6455
/// requires of clients, with a random masking key.
pub fn encode_client_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut key = [0u8; 4];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut key);
    }

    let mut frame = Vec::with_capacity(payload.len() + 14);
    frame.push(0x80 | opcode);
    let len = payload.len();
    if len < 126 {
        frame.push(0x80 | len as u8);
    } else if len <= u16::MAX as usize {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(0x80 | 127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    frame.extend_from_slice(&key);
    frame.extend(payload.iter().enumerate().map(|(index, byte)| byte ^ key[index % 4]));
    frame
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamMessage {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close,
}

struct RawFrame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

async fn read_frame<S: AsyncRead + Unpin>(stream: &mut S) -> Option<RawFrame> {
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).await.ok()?;
    let fin = header[0] & 0x80 != 0;
    let opcode = header[0] & 0x0f;
    let masked = header[1] & 0x80 != 0;
    let mut len = (header[1] & 0x7f) as u64;
    if len == 126 {
        let mut ext = [0u8; 2];
        stream.read_exact(&mut ext).await.ok()?;
        len = u16::from_be_bytes(ext) as u64;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        stream.read_exact(&mut ext).await.ok()?;
        len = u64::from_be_bytes(ext);
    }

    let mut mask_key = [0u8; 4];
    if masked {
        stream.read_exact(&mut mask_key).await.ok()?;
    }

    let mut payload = vec![0u8; len as usize];
    if len > 0 {
        stream.read_exact(&mut payload).await.ok()?;
    }
    if masked {
        for (index, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask_key[index % 4];
        }
    }

    Some(RawFrame { fin, opcode, payload })
}

/// Reads the next complete message from the upstream WebSocket, reassembling
/// fragmented frames. Control frames are returned as they arrive.
pub async fn read_upstream_message<S: AsyncRead + Unpin>(stream: &mut S) -> Option<UpstreamMessage> {
    let mut data: Vec<u8> = Vec::new();
    let mut data_opcode: u8 = 0;

    loop {
        let frame = read_frame(stream).await?;
        match frame.opcode {
            0x9 => return Some(UpstreamMessage::Ping(frame.payload)),
            0xA => return Some(UpstreamMessage::Pong(frame.payload)),
            0x8 => return Some(UpstreamMessage::Close),
            0x1 | 0x2 => {
                data_opcode = frame.opcode;
                data = frame.payload;
                if frame.fin {
                    break;
                }
            }
            0x0 => {
                data.extend_from_slice(&frame.payload);
                if frame.fin {
                    break;
                }
            }
            _ => return None,
        }
    }

    Some(if data_opcode == 0x1 {
        UpstreamMessage::Text(String::from_utf8_lossy(&data).into_owned())
    } else {
        UpstreamMessage::Binary(data)
    })
}

/// A parsed HTTP response: status, headers, and body.
pub type HttpResponseParts = (u16, Vec<(String, String)>, Vec<u8>);

/// Parses a complete HTTP/1.1 response (as read to end-of-stream): status,
/// headers, and body with chunked transfer-decoding applied.
pub fn parse_http_response(raw: &[u8]) -> Option<HttpResponseParts> {
    let split = raw.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let mut body = raw[split + 4..].to_vec();

    let mut lines = head.lines();
    let status: u16 = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;

    let mut headers = Vec::new();
    let mut chunked = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let value = value.trim().to_owned();
            if name.eq_ignore_ascii_case("transfer-encoding") && value.to_ascii_lowercase().contains("chunked") {
                chunked = true;
            }
            headers.push((name.trim().to_owned(), value));
        }
    }
    if chunked {
        body = dechunk(&body);
    }

    Some((status, headers, body))
}

fn dechunk(body: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::new();
    let mut rest = body;
    while let Some(line_end) = rest.windows(2).position(|w| w == b"\r\n") {
        let Ok(size) = usize::from_str_radix(String::from_utf8_lossy(&rest[..line_end]).trim(), 16) else {
            break;
        };
        if size == 0 {
            break;
        }
        let start = line_end + 2;
        let end = (start + size).min(rest.len());
        decoded.extend_from_slice(&rest[start..end]);
        let next = (end + 2).min(rest.len());
        rest = &rest[next..];
    }
    decoded
}

/// A fresh `Sec-WebSocket-Key` value: base64 of 16 random bytes.
pub fn websocket_key() -> String {
    let mut key = [0u8; 16];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut key);
    }
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(24);
    for chunk in key.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        encoded.push(TABLE[(triple >> 18) as usize & 63] as char);
        encoded.push(TABLE[(triple >> 12) as usize & 63] as char);
        encoded.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            TABLE[triple as usize & 63] as char
        } else {
            '='
        });
    }
    encoded
}

/// Writes one client-masked frame to the upstream WebSocket.
pub async fn write_client_frame<S: AsyncWrite + Unpin>(
    stream: &mut S,
    opcode: u8,
    payload: &[u8],
) -> std::io::Result<()> {
    stream.write_all(&encode_client_frame(opcode, payload)).await
}
