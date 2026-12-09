use std::path::PathBuf;

use app::services::csv::to_csv;
use app::services::docker::tar::{TarEntry, build_tar};
use app::services::docker::{
    DockerClient, DockerClientLike, DockerClientOptions, generate_notebook_token, registry_host_for,
    space_name_for_user,
};
use app::services::notebook_proxy::{
    encode_client_frame, is_notebook_proxy_path, read_upstream_message, upstream_path_for, upstream_ws_path,
};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn csv_quotes_fields_containing_special_characters() {
    let csv = to_csv(
        &["id".to_owned(), "notes".to_owned()],
        &[
            vec![json!(1), json!("plain")],
            vec![json!(2), json!("has, comma")],
            vec![json!(3), json!("has \"quote\"")],
            vec![json!(4), json!("line\nbreak")],
            vec![json!(null), json!(true)],
        ],
    );

    assert_eq!(
        csv,
        "id,notes\n1,plain\n2,\"has, comma\"\n3,\"has \"\"quote\"\"\"\n4,\"line\nbreak\"\n,true\n"
    );
}

#[test]
fn space_names_slugify_the_email_and_keep_the_user_id() {
    assert_eq!(
        space_name_for_user(7, "Jane.Doe+test@Example.COM"),
        "pacuare-7-jane-doe-test-example-com"
    );
    assert_eq!(space_name_for_user(3, "_odd__name-"), "pacuare-3-odd-name");
}

#[test]
fn space_names_are_truncated_to_forty_slug_characters() {
    let email = format!("{}@example.com", "a".repeat(80));
    let name = space_name_for_user(9, &email);
    assert_eq!(name, format!("pacuare-9-{}", "a".repeat(40)));
}

#[test]
fn registry_hosts_are_parsed_from_image_refs() {
    assert_eq!(
        registry_host_for("quay.io/aspr/pacuare3-notebook:latest").as_deref(),
        Some("quay.io")
    );
    assert_eq!(
        registry_host_for("localhost:5000/team/image:tag").as_deref(),
        Some("localhost:5000")
    );
    assert_eq!(registry_host_for("postgres:16"), None);
    assert_eq!(registry_host_for("library/postgres:16"), None);
    assert_eq!(registry_host_for("aspr/pacuare3-notebook"), None);
}

#[laravel::test]
async fn notebook_tokens_are_128_hex_characters(_app: laravel::Application) -> laravel::Result<()> {
    let first = generate_notebook_token().await?;
    let second = generate_notebook_token().await?;

    assert_eq!(first.len(), 128);
    assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_ne!(first, second);

    Ok(())
}

#[test]
fn tar_archives_carry_ustar_headers_and_zero_end_blocks() -> laravel::Result<()> {
    let tar = build_tar(&[
        TarEntry {
            path: "pacuare_raw.csv",
            content: "id,name\n1,P-001\n",
        },
        TarEntry {
            path: ".reseed",
            content: "",
        },
    ])?;

    assert_eq!(tar.len() % 512, 0);
    assert!(tar.ends_with(&[0u8; 1024]), "two zero blocks end the archive");

    // First header: name at 0, size as octal at 124, ustar magic at 257.
    assert_eq!(&tar[0..16], b"pacuare_raw.csv\0");
    assert_eq!(&tar[257..263], b"ustar\0");
    let size_field = String::from_utf8_lossy(&tar[124..136]);
    let size = usize::from_str_radix(size_field.trim_matches('\0').trim(), 8).unwrap();
    assert_eq!(size, "id,name\n1,P-001\n".len());

    // The header checksum is the plain byte sum with the field blanked to
    // spaces.
    let stored = usize::from_str_radix(String::from_utf8_lossy(&tar[148..154]).trim(), 8).unwrap();
    let recomputed: usize = tar[..512]
        .iter()
        .enumerate()
        .map(|(index, byte)| {
            if (148..156).contains(&index) {
                b' ' as usize
            } else {
                *byte as usize
            }
        })
        .sum();
    assert_eq!(stored, recomputed);

    Ok(())
}

#[test]
fn tar_rejects_names_too_long_for_ustar() {
    let path = "x".repeat(101);
    let result = build_tar(&[TarEntry {
        path: &path,
        content: "",
    }]);
    assert!(result.is_err());
}

#[test]
fn notebook_proxy_paths_strip_the_prefix() {
    assert!(is_notebook_proxy_path("/notebook/app"));
    assert!(is_notebook_proxy_path("/notebook/app/kernel"));
    assert!(!is_notebook_proxy_path("/notebook/apple"));
    assert!(!is_notebook_proxy_path("/settings"));

    assert_eq!(upstream_path_for("/notebook/app", ""), "/");
    assert_eq!(upstream_path_for("/notebook/app/", ""), "/");
    assert_eq!(
        upstream_path_for("/notebook/app/kernel/socket", "?token=1"),
        "/kernel/socket?token=1"
    );
    assert_eq!(upstream_ws_path("/notebook/app/ws?x=2"), "/ws?x=2");
}

#[test]
fn client_frames_are_masked_and_round_trip() {
    let frame = encode_client_frame(0x1, b"hello");
    assert_eq!(frame[0], 0x80 | 0x1);
    assert_eq!(frame[1], 0x80 | 5, "payload length with mask bit set");

    let key = &frame[2..6];
    let payload: Vec<u8> = frame[6..]
        .iter()
        .enumerate()
        .map(|(index, byte)| byte ^ key[index % 4])
        .collect();
    assert_eq!(payload, b"hello");
}

#[laravel::test]
async fn upstream_messages_reassemble_fragments(_app: laravel::Application) -> laravel::Result<()> {
    let (mut client, mut server) = tokio::io::duplex(1024);

    // "hel" as a non-final text frame, "lo" as the final continuation.
    let mut first = vec![0x01u8, 3];
    first.extend_from_slice(b"hel");
    let mut second = vec![0x80u8, 2];
    second.extend_from_slice(b"lo");

    tokio::spawn(async move {
        server.write_all(&first).await.unwrap();
        server.write_all(&second).await.unwrap();
    });

    let message = read_upstream_message(&mut client).await.expect("a message");
    assert_eq!(
        message,
        app::services::notebook_proxy::UpstreamMessage::Text("hello".to_owned())
    );

    Ok(())
}

/// A tiny fake Docker daemon on a Unix socket, answering canned responses
/// keyed by request path.
struct FakeDaemon {
    socket_path: PathBuf,
    requests: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl FakeDaemon {
    async fn start() -> Self {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("pacuare3-test-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let socket_path = dir.join("docker.sock");
        let _ = std::fs::remove_file(&socket_path);

        let listener = tokio::net::UnixListener::bind(&socket_path).unwrap();
        let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded = requests.clone();

        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let recorded = recorded.clone();
                tokio::spawn(async move {
                    // Read the request head, then exactly Content-Length
                    // body bytes, and record "METHOD path".
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let head_end;
                    loop {
                        let n = stream.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(position) = buf.windows(4).position(|window| window == b"\r\n\r\n") {
                            head_end = position + 4;
                            break;
                        }
                    }
                    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
                    let content_length: usize = head
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|value| value.trim().parse().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    while buf.len() < head_end + content_length {
                        let n = stream.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }

                    let request_line = head.lines().next().unwrap_or_default().to_owned();
                    recorded.lock().unwrap().push(request_line.clone());
                    let response = canned_response(&request_line);
                    let _ = stream.write_all(response.as_bytes()).await;
                });
            }
        });

        Self { socket_path, requests }
    }

    fn client(&self) -> DockerClient {
        DockerClient::new(DockerClientOptions {
            socket_path: self.socket_path.to_string_lossy().into_owned(),
            api_version: "v1.41".to_owned(),
            registry_auth: None,
        })
    }
}

fn canned_response(request_line: &str) -> String {
    let (method, path) = {
        let mut parts = request_line.split_whitespace();
        (parts.next().unwrap_or_default(), parts.next().unwrap_or_default())
    };
    let bare = path.split('?').next().unwrap_or(path);

    let (status, body) = match (method, bare) {
        ("GET", p) if p.contains("/networks/missing-net") => (404, "{\"message\":\"network not found\"}"),
        ("POST", p) if p.contains("/networks/create") => (201, "{\"Id\":\"net1\"}"),
        ("GET", p) if p.contains("/containers/gone/json") => (404, "{\"message\":\"No such container\"}"),
        ("GET", p) if p.contains("/containers/present/json") => (
            200,
            "{\"Id\":\"abc123\",\"State\":{\"Running\":true},\"NetworkSettings\":{\"Networks\":{\"pacuare-spaces\":{\"IPAddress\":\"172.19.0.5\"}}}}",
        ),
        ("POST", p) if p.contains("/images/create") => (
            200,
            "{\"status\":\"Pulling\"}\n{\"error\":\"denied: requested access\"}\n",
        ),
        _ => (200, "{}"),
    };

    format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[laravel::test]
async fn docker_client_creates_a_missing_network(_app: laravel::Application) -> laravel::Result<()> {
    let daemon = FakeDaemon::start().await;
    let client = daemon.client();

    client.ensure_network("missing-net").await?;

    let requests = daemon.requests.lock().unwrap().clone();
    assert!(
        requests.iter().any(|r| r.contains("GET /v1.41/networks/missing-net")),
        "{requests:?}"
    );
    assert!(
        requests.iter().any(|r| r.contains("POST /v1.41/networks/create")),
        "{requests:?}"
    );

    Ok(())
}

#[laravel::test]
async fn docker_client_inspects_containers(_app: laravel::Application) -> laravel::Result<()> {
    let daemon = FakeDaemon::start().await;
    let client = daemon.client();

    assert!(client.inspect_container("gone", "pacuare-spaces").await?.is_none());

    let info = client
        .inspect_container("present", "pacuare-spaces")
        .await?
        .expect("container info");
    assert_eq!(info.id, "abc123");
    assert!(info.running);
    assert_eq!(info.ip_address.as_deref(), Some("172.19.0.5"));

    Ok(())
}

#[laravel::test]
async fn docker_client_surfaces_pull_errors(_app: laravel::Application) -> laravel::Result<()> {
    let daemon = FakeDaemon::start().await;
    let client = daemon.client();

    let result = client.pull_image("quay.io/aspr/pacuare3-notebook:latest").await;
    let error = result.expect_err("pull failure surfaces");
    assert!(error.to_string().contains("denied"), "{error}");

    Ok(())
}
