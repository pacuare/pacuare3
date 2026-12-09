use tokio::fs;

/// Equivalent to `openssl rand -hex 64`: 64 random bytes, hex-encoded.
pub async fn generate_notebook_token() -> laravel::Result<String> {
    let mut buf = vec![0u8; 64];
    {
        use tokio::io::AsyncReadExt;
        let mut file = fs::File::open("/dev/urandom").await?;
        file.read_exact(&mut buf).await?;
    }
    Ok(buf.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The container/volume name for a user's space. The numeric id (unique per
/// user) guards against two different emails sanitizing down to the same
/// slug and colliding on one space.
pub fn space_name_for_user(id: i64, email: &str) -> String {
    let mut slug = String::with_capacity(email.len());
    let mut last_was_dash = true; // also trims leading separators
    for ch in email.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            last_was_dash = false;
        } else if !last_was_dash {
            slug.push('-');
            last_was_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    slug.truncate(40);
    format!("pacuare-{id}-{slug}")
}

/// The registry host portion of an image ref, e.g. `quay.io` out of
/// `quay.io/aspr/pacuare3-notebook:latest` -- `None` for a bare Docker Hub
/// name like `postgres:16` or `library/postgres:16`.
pub fn registry_host_for(image: &str) -> Option<String> {
    let (first, _) = image.split_once('/')?;
    let looks_like_host = first.contains('.') || first.contains(':') || first == "localhost";
    looks_like_host.then(|| first.to_owned())
}
