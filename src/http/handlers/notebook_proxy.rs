use laravel::auth::Auth;
use laravel::axum::body::Body;
use laravel::axum::http::{HeaderMap, StatusCode};
use laravel::axum::response::Response;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use crate::models::User;
use crate::services::auth::resolve_app_user;
use crate::services::notebook_proxy::{
    NotebookTarget, parse_http_response, resolve_notebook_target, upstream_host_port, upstream_path_for,
    upstream_ws_path,
};

type AxumRequest = laravel::axum::extract::Request<Body>;

/// Proxies `/notebook/app/*` (the embedded marimo iframe) to the current
/// user's own ready space, byte-for-byte, authenticating upstream with a
/// Bearer token instead of relying on marimo's own cookie. WebSocket
/// upgrades (marimo's kernel socket) are forwarded as a raw handshake and
/// then spliced.
pub async fn handle(auth: Auth<User>, request: AxumRequest) -> laravel::Result<Response> {
    let (parts, body) = request.into_parts();

    let Some(user) = auth.user().await? else {
        return Ok(text_response(StatusCode::UNAUTHORIZED, "Unauthorized"));
    };
    let Some(app_user) = resolve_app_user(&user).await? else {
        return Ok(text_response(StatusCode::UNAUTHORIZED, "Unauthorized"));
    };
    let Some(target) = resolve_notebook_target(&app_user).await? else {
        return Ok(text_response(StatusCode::NOT_FOUND, "Not Found"));
    };

    let path = parts.uri.path().to_owned();
    let search = parts.uri.query().map_or_else(String::new, |query| format!("?{query}"));

    if is_websocket_upgrade(&parts.headers) {
        return relay_upgrade(parts, &target, &path, &search).await;
    }

    let body_bytes = laravel::axum::body::to_bytes(body, usize::MAX)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();

    proxy_http(&parts.method, &parts.headers, &target, &path, &search, &body_bytes).await
}

fn is_websocket_upgrade(headers: &HeaderMap) -> bool {
    let upgrade = headers
        .get("upgrade")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let connection = headers
        .get("connection")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    upgrade.eq_ignore_ascii_case("websocket") && connection.to_ascii_lowercase().contains("upgrade")
}

fn text_response(status: StatusCode, text: &str) -> Response {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain")
        .body(Body::from(text.to_owned()))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

async fn proxy_http(
    method: &laravel::axum::http::Method,
    headers: &HeaderMap,
    target: &NotebookTarget,
    path: &str,
    search: &str,
    body: &[u8],
) -> laravel::Result<Response> {
    let Some((host, port)) = upstream_host_port(&target.url) else {
        return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
    };

    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {host}:{port}\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        upstream_path_for(path, search),
        target.token,
        body.len()
    );
    // Never forward our own (or any) cookie upstream: the space runs the
    // user's own arbitrary notebook code, and our httpOnly cookie is still
    // readable by the server process it's sent to.
    for (name, value) in headers_to_forward(headers) {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");

    // A just-started space's marimo may take a few seconds to bind its
    // port after provisioning reports ready. Retry briefly -- only
    // connect failures and unparseable (empty) responses, and only
    // re-sending the request for idempotent methods -- so the first
    // iframe load does not stick on a 502 made during that window.
    let idempotent = method == laravel::axum::http::Method::GET || method == laravel::axum::http::Method::HEAD;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut sent = false;
    let (status, response_headers, response_body) = loop {
        let attempt = async {
            let mut stream = TcpStream::connect((host.as_str(), port)).await.ok()?;
            sent = true;
            stream.write_all(head.as_bytes()).await.ok()?;
            stream.write_all(body).await.ok()?;
            let mut raw = Vec::new();
            stream.read_to_end(&mut raw).await.ok()?;
            parse_http_response(&raw)
        }
        .await;

        if let Some(parsed) = attempt {
            break parsed;
        }
        // Connect failures never sent anything, so they are always safe
        // to retry; once a non-idempotent body is sent, never send again.
        if (sent && !idempotent) || std::time::Instant::now() >= deadline {
            return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
        }
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    };

    let mut builder = Response::builder().status(status);
    for (name, value) in response_headers {
        let lower = name.to_ascii_lowercase();
        if lower == "connection" || lower == "transfer-encoding" || lower == "content-length" {
            continue;
        }
        builder = builder.header(name, value);
    }

    Ok(builder.body(Body::from(response_body))?)
}

fn headers_to_forward(headers: &HeaderMap) -> Vec<(String, String)> {
    let mut forwarded = Vec::new();
    for (name, value) in headers {
        let lower = name.as_str().to_ascii_lowercase();
        // `origin` is dropped too: marimo rejects browser-originated
        // WebSocket handshakes whose origin is not its own address, and
        // these requests are authenticated server-side with our Bearer
        // token, not by the browser's origin. `sec-websocket-extensions`
        // is dropped so marimo never negotiates permessage-deflate: our
        // relayed 101 does not echo the extension header back, and a
        // browser that offered it cannot decode compressed frames.
        if matches!(
            lower.as_str(),
            "host"
                | "cookie"
                | "authorization"
                | "content-length"
                | "connection"
                | "origin"
                | "sec-websocket-extensions"
        ) {
            continue;
        }
        if let Ok(value) = value.to_str() {
            forwarded.push((name.to_string(), value.to_owned()));
        }
    }
    forwarded
}

/// Forwards the browser's WebSocket handshake (with our Bearer token
/// injected) upstream, answers the browser with the upstream's own `101`
/// accept value, then splices the two sockets together byte-for-byte.
async fn relay_upgrade(
    mut parts: laravel::axum::http::request::Parts,
    target: &NotebookTarget,
    path: &str,
    search: &str,
) -> laravel::Result<Response> {
    let Some(on_upgrade) = parts.extensions.remove::<hyper::upgrade::OnUpgrade>() else {
        return Ok(text_response(StatusCode::BAD_REQUEST, "Bad Request"));
    };
    let Some((host, port)) = upstream_host_port(&target.url) else {
        return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
    };
    let Ok(upstream) = TcpStream::connect((host.as_str(), port)).await else {
        return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
    };
    let (read_half, mut write_half) = tokio::io::split(upstream);
    let mut reader = BufReader::new(read_half);

    let mut handshake = format!(
        "GET {} HTTP/1.1\r\nHost: {host}:{port}\r\nAuthorization: Bearer {}\r\n",
        upstream_ws_path(&upstream_path_for(path, search)),
        target.token
    );
    for (name, value) in headers_to_forward(&parts.headers) {
        handshake.push_str(&format!("{name}: {value}\r\n"));
    }
    handshake.push_str("Connection: Upgrade\r\n\r\n");

    if write_half.write_all(handshake.as_bytes()).await.is_err() {
        return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
    }

    let mut status_line = String::new();
    if reader.read_line(&mut status_line).await.is_err() {
        return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
    }
    let mut accept: Option<String> = None;
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) | Err(_) => return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway")),
            Ok(_) if line == "\r\n" || line == "\n" => break,
            Ok(_) => {
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("sec-websocket-accept")
                {
                    accept = Some(value.trim().to_owned());
                }
            }
        }
    }
    if !status_line.contains(" 101 ") || accept.is_none() {
        return Ok(text_response(StatusCode::BAD_GATEWAY, "Bad Gateway"));
    }

    tokio::spawn(async move {
        let Ok(upgraded) = on_upgrade.await else {
            return;
        };
        let (mut browser_read, mut browser_write) = tokio::io::split(hyper_util::rt::TokioIo::new(upgraded));
        let to_browser = tokio::io::copy(&mut reader, &mut browser_write);
        let to_upstream = tokio::io::copy(&mut browser_read, &mut write_half);
        let _ = futures_util::future::join(to_browser, to_upstream).await;
    });

    Ok(Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header("upgrade", "websocket")
        .header("connection", "Upgrade")
        .header("sec-websocket-accept", accept.unwrap_or_default())
        .body(Body::empty())?)
}
