//! A minimal USTAR tar builder -- just enough to upload a handful of small
//! text files to a container via the Docker `PUT /containers/{id}/archive`
//! endpoint, which expects a tar stream. No external dependency: the format
//! is small and fully specified (POSIX.1-1988 ustar).

const BLOCK_SIZE: usize = 512;

pub struct TarEntry<'a> {
    pub path: &'a str,
    pub content: &'a str,
}

fn octal_field(value: u64, width: usize) -> Vec<u8> {
    let digits = format!("{value:o}");
    let mut field = vec![b'0'; width - 1 - digits.len()];
    field.extend_from_slice(digits.as_bytes());
    field.push(0);
    field
}

fn build_header(name: &str, size: usize, mtime_seconds: u64) -> laravel::Result<Vec<u8>> {
    if name.len() > 100 {
        return Err(laravel::Error::msg(format!(
            "tar entry name too long for ustar: {name}"
        )));
    }

    let mut header = vec![0u8; BLOCK_SIZE];
    header[0..name.len()].copy_from_slice(name.as_bytes());
    header[100..108].copy_from_slice(&octal_field(0o644, 8)); // mode
    header[108..116].copy_from_slice(&octal_field(0, 8)); // uid
    header[116..124].copy_from_slice(&octal_field(0, 8)); // gid
    header[124..136].copy_from_slice(&octal_field(size as u64, 12)); // size
    header[136..148].copy_from_slice(&octal_field(mtime_seconds, 12)); // mtime
    header[148..156].fill(b' '); // chksum: eight ASCII spaces while computing
    header[156] = b'0'; // typeflag: regular file
    header[257..263].copy_from_slice(b"ustar\0"); // magic
    header[263..265].copy_from_slice(b"00"); // ustar version

    let checksum: u32 = header.iter().map(|&byte| byte as u32).sum();
    // Six octal digits, then NUL and a space.
    let digits = format!("{checksum:06o}");
    header[148..154].copy_from_slice(digits.as_bytes());
    header[154] = 0;
    header[155] = b' ';

    Ok(header)
}

fn pad_to_block(buf: &[u8]) -> Vec<u8> {
    let remainder = buf.len() % BLOCK_SIZE;
    if remainder == 0 {
        return buf.to_vec();
    }
    let mut padded = buf.to_vec();
    padded.resize(buf.len() + (BLOCK_SIZE - remainder), 0);
    padded
}

/// Builds a tar archive of plain text files, suitable for the Docker
/// archive-upload endpoint.
pub fn build_tar(entries: &[TarEntry<'_>]) -> laravel::Result<Vec<u8>> {
    let mtime_seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);

    let mut parts: Vec<u8> = Vec::new();
    for entry in entries {
        parts.extend(build_header(entry.path, entry.content.len(), mtime_seconds)?);
        parts.extend(pad_to_block(entry.content.as_bytes()));
    }
    parts.resize(parts.len() + BLOCK_SIZE * 2, 0); // two zero-filled blocks mark the end
    Ok(parts)
}
