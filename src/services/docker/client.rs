//! Minimal client for the Docker Engine API (https://docs.docker.com/engine/api/),
//! talking to the host's daemon over its Unix socket. Covers just what
//! provisioning a per-user "space" needs: a network to reach containers on,
//! a persistent volume, a container built from it, files uploaded onto that
//! volume before first boot, and pulling a fresh image for updates.

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

/// The fixed port every space's marimo server listens on inside its container.
pub const NOTEBOOK_PORT: u16 = 8080;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerInfo {
    pub id: String,
    pub running: bool,
    /// The container's address on the network, or `None` if it isn't
    /// attached (yet).
    pub ip_address: Option<String>,
    /// The host port the notebook port is published on (loopback), if any.
    pub mapped_port: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct CreateContainerOptions<'a> {
    pub image: &'a str,
    pub volume_name: &'a str,
    /// Where the volume is mounted inside the container. Defaults to `/data`.
    pub volume_mount_path: &'a str,
    pub network: &'a str,
    pub env: &'a [(&'a str, &'a str)],
}

/// The subset of `DockerClient` that provisioning depends on -- lets tests
/// supply a fake.
pub trait DockerClientLike {
    fn ensure_network(&self, name: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
    fn create_volume(&self, name: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
    fn remove_volume(&self, name: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
    fn inspect_container<'a>(
        &'a self,
        name: &'a str,
        network: &'a str,
    ) -> impl std::future::Future<Output = laravel::Result<Option<ContainerInfo>>> + Send + 'a;
    fn create_container<'a>(
        &'a self,
        name: &'a str,
        options: &'a CreateContainerOptions<'a>,
    ) -> impl std::future::Future<Output = laravel::Result<String>> + Send + 'a;
    fn start_container(&self, id: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
    fn stop_container(&self, id: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
    fn remove_container(&self, id: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
    fn put_archive<'a>(
        &'a self,
        id: &'a str,
        path: &'a str,
        tar: &'a [u8],
    ) -> impl std::future::Future<Output = laravel::Result<()>> + Send + 'a;
    fn pull_image(&self, image: &str) -> impl std::future::Future<Output = laravel::Result<()>> + Send;
}

fn parse_container_info(data: &Value, network: &str) -> Option<ContainerInfo> {
    let id = data.get("Id")?.as_str()?.to_owned();
    let running = data.pointer("/State/Running").and_then(Value::as_bool).unwrap_or(false);
    let ip_address = data
        .pointer(&format!("/NetworkSettings/Networks/{network}/IPAddress"))
        .and_then(Value::as_str)
        .filter(|ip| !ip.is_empty())
        .map(str::to_owned);
    let mapped_port = data
        .pointer(&format!("/NetworkSettings/Ports/{NOTEBOOK_PORT}~1tcp/0/HostPort"))
        .and_then(Value::as_str)
        .and_then(|port| port.parse().ok());
    Some(ContainerInfo {
        id,
        running,
        ip_address,
        mapped_port,
    })
}

pub struct DockerClientOptions {
    /// Path to the Docker daemon's Unix socket.
    pub socket_path: String,
    /// Docker Engine API version to address.
    pub api_version: String,
    /// Base64-encoded `X-Registry-Auth` JSON, for pulling from a private
    /// registry.
    pub registry_auth: Option<String>,
}

struct RawResponse {
    status: u16,
    body: Vec<u8>,
}

pub struct DockerClient {
    socket_path: String,
    api_version: String,
    registry_auth: Option<String>,
}

impl DockerClient {
    pub fn new(options: DockerClientOptions) -> Self {
        Self {
            socket_path: options.socket_path,
            api_version: options.api_version,
            registry_auth: options.registry_auth,
        }
    }

    async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> laravel::Result<RawResponse> {
        let mut stream = UnixStream::connect(&self.socket_path).await.map_err(|error| {
            laravel::Error::msg(format!(
                "Cannot connect to the Docker daemon at {}: {error}",
                self.socket_path
            ))
        })?;

        let mut request = format!(
            "{method} /{api}{path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n",
            api = self.api_version
        );
        for (name, value) in headers {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        if let Some(body) = body {
            request.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        request.push_str("\r\n");

        stream.write_all(request.as_bytes()).await?;
        if let Some(body) = body {
            stream.write_all(body).await?;
        }

        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await?;

        let split =
            find_header_end(&raw).ok_or_else(|| laravel::Error::msg("Malformed response from the Docker daemon"))?;
        let head = String::from_utf8_lossy(&raw[..split]).into_owned();
        let mut body_bytes = raw[split + 4..].to_vec();

        let mut lines = head.lines();
        let status_line = lines.next().unwrap_or_default();
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);

        let chunked = lines.any(|line| {
            let lower = line.to_ascii_lowercase();
            lower.starts_with("transfer-encoding:") && lower.contains("chunked")
        });
        if chunked {
            body_bytes = dechunk(&body_bytes);
        }

        Ok(RawResponse {
            status,
            body: body_bytes,
        })
    }

    async fn json(&self, method: &str, path: &str, body: Option<&Value>) -> laravel::Result<Value> {
        let (headers, body_bytes) = match body {
            Some(body) => {
                let bytes = serde_json::to_vec(body)?;
                (vec![("Content-Type", "application/json")], Some(bytes))
            }
            None => (Vec::new(), None),
        };

        let response = self.request(method, path, &headers, body_bytes.as_deref()).await?;

        if response.status >= 400 {
            return Err(api_error(method, path, &response));
        }
        if response.body.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&response.body)?)
    }
}

fn api_error(method: &str, path: &str, response: &RawResponse) -> laravel::Error {
    let detail = String::from_utf8_lossy(&response.body);
    let detail = detail.trim();
    if detail.is_empty() {
        laravel::Error::msg(format!("Docker API {method} {path} failed with {}", response.status))
    } else {
        laravel::Error::msg(format!(
            "Docker API {method} {path} failed with {}: {detail}",
            response.status
        ))
    }
}

fn find_header_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|window| window == b"\r\n\r\n")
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

/// Percent-encodes one path segment. Docker names and ids are already safe,
/// but emails in paths and registry refs are not.
fn encode_segment(segment: &str) -> String {
    let mut encoded = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(byte as char),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

impl DockerClientLike for DockerClient {
    async fn ensure_network(&self, name: &str) -> laravel::Result<()> {
        let existing = self
            .request("GET", &format!("/networks/{}", encode_segment(name)), &[], None)
            .await?;
        if existing.status == 200 {
            return Ok(());
        }
        self.json(
            "POST",
            "/networks/create",
            Some(&json!({ "Name": name, "Driver": "bridge" })),
        )
        .await?;
        Ok(())
    }

    async fn create_volume(&self, name: &str) -> laravel::Result<()> {
        // Idempotent: creating a volume with a name that already exists just
        // returns the existing volume instead of erroring.
        self.json("POST", "/volumes/create", Some(&json!({ "Name": name })))
            .await?;
        Ok(())
    }

    async fn remove_volume(&self, name: &str) -> laravel::Result<()> {
        let response = self
            .request(
                "DELETE",
                &format!("/volumes/{}?force=true", encode_segment(name)),
                &[],
                None,
            )
            .await?;
        if response.status >= 400 && response.status != 404 {
            return Err(api_error("DELETE", name, &response));
        }
        Ok(())
    }

    async fn inspect_container(&self, name: &str, network: &str) -> laravel::Result<Option<ContainerInfo>> {
        let response = self
            .request("GET", &format!("/containers/{}/json", encode_segment(name)), &[], None)
            .await?;
        if response.status == 404 {
            return Ok(None);
        }
        if response.status >= 400 {
            return Err(api_error("GET", name, &response));
        }
        let data: Value = serde_json::from_slice(&response.body)?;
        Ok(parse_container_info(&data, network))
    }

    async fn create_container<'a>(
        &'a self,
        name: &'a str,
        options: &'a CreateContainerOptions<'a>,
    ) -> laravel::Result<String> {
        let env: Vec<String> = options
            .env
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        let port = format!("{NOTEBOOK_PORT}/tcp");
        let data = self
            .json(
                "POST",
                &format!("/containers/create?name={}", encode_segment(name)),
                Some(&json!({
                    "Image": options.image,
                    "Env": env,
                    "ExposedPorts": { port.clone(): {} },
                    "HostConfig": {
                        "Binds": [format!("{}:{}", options.volume_name, options.volume_mount_path)],
                        // Publish the notebook port on loopback with an
                        // ephemeral host port, so the app can reach marimo
                        // even when it is not itself on the spaces network
                        // (the usual local-development topology). The
                        // bridge address remains the fallback.
                        "PortBindings": { port.clone(): [{"HostIp": "127.0.0.1", "HostPort": "0"}] },
                        "RestartPolicy": { "Name": "unless-stopped" },
                    },
                    "NetworkingConfig": {
                        "EndpointsConfig": { options.network: {} },
                    },
                })),
            )
            .await?;
        let id = data.get("Id").and_then(Value::as_str).unwrap_or_default().to_owned();
        Ok(id)
    }

    async fn start_container(&self, id: &str) -> laravel::Result<()> {
        let response = self
            .request("POST", &format!("/containers/{}/start", encode_segment(id)), &[], None)
            .await?;
        // 304 = already started; treat as success rather than an error.
        if response.status >= 400 && response.status != 304 {
            return Err(api_error("POST", id, &response));
        }
        Ok(())
    }

    async fn stop_container(&self, id: &str) -> laravel::Result<()> {
        let response = self
            .request(
                "POST",
                &format!("/containers/{}/stop?t=10", encode_segment(id)),
                &[],
                None,
            )
            .await?;
        // 304 = already stopped, 404 = already gone; both are fine here.
        if response.status >= 400 && response.status != 304 && response.status != 404 {
            return Err(api_error("POST", id, &response));
        }
        Ok(())
    }

    async fn remove_container(&self, id: &str) -> laravel::Result<()> {
        let response = self
            .request(
                "DELETE",
                &format!("/containers/{}?force=true", encode_segment(id)),
                &[],
                None,
            )
            .await?;
        if response.status >= 400 && response.status != 404 {
            return Err(api_error("DELETE", id, &response));
        }
        Ok(())
    }

    async fn put_archive(&self, id: &str, path: &str, tar: &[u8]) -> laravel::Result<()> {
        let response = self
            .request(
                "PUT",
                &format!(
                    "/containers/{}/archive?path={}",
                    encode_segment(id),
                    encode_segment(path)
                ),
                &[("Content-Type", "application/x-tar")],
                Some(tar),
            )
            .await?;
        if response.status >= 400 {
            return Err(api_error("PUT", id, &response));
        }
        Ok(())
    }

    async fn pull_image(&self, image: &str) -> laravel::Result<()> {
        let mut headers: Vec<(&str, &str)> = Vec::new();
        if let Some(auth) = &self.registry_auth {
            headers.push(("X-Registry-Auth", auth.as_str()));
        }

        let response = self
            .request(
                "POST",
                &format!("/images/create?fromImage={}", encode_segment(image)),
                &headers,
                None,
            )
            .await?;
        if response.status >= 400 {
            return Err(api_error("POST", image, &response));
        }

        // The response is a stream of NDJSON progress events; a failure
        // surfaces as an `error` field in one of those events rather than a
        // bad status.
        let text = String::from_utf8_lossy(&response.body);
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(event) = serde_json::from_str::<Value>(line)
                && let Some(error) = event.get("error").and_then(Value::as_str)
            {
                return Err(laravel::Error::msg(format!("Failed to pull image {image}: {error}")));
            }
        }
        Ok(())
    }
}
