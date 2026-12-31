use ring::{digest, signature};
use semver::Version;

#[cfg(all(windows, target_arch = "x86_64"))]
pub mod windows;

fn read_package(
    mut input: impl std::io::Read,
    limit: u64,
    total: Option<u64>,
    mut progress: impl FnMut(u64),
) -> std::io::Result<Vec<u8>> {
    use std::io::{Error, ErrorKind};
    if total.is_some_and(|n| n > limit) {
        return Err(Error::other("package exceeds limit"));
    }
    let mut result = Vec::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut reported = 0;
    loop {
        let count = match input.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let length = result.len() as u64 + count as u64;
        if length > limit || total.is_some_and(|size| length > size) {
            return Err(Error::other("package exceeds limit"));
        }
        result.extend_from_slice(
            buffer
                .get(..count)
                .ok_or_else(|| Error::other("invalid read size"))?,
        );
        if length - reported >= 65536 {
            progress(length);
            reported = length;
        }
    }
    let length = result.len() as u64;
    if total.is_some_and(|n| n != length) || length == 0 {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    if length != reported {
        progress(length);
    }
    Ok(result)
}

fn candidate(text: &str, current: &str) -> Option<Version> {
    let v = Version::parse(text).ok()?;
    (v.pre.is_empty() && v.build.is_empty() && v > Version::parse(current).ok()?).then_some(v)
}

fn verified(key: &[u8], version: &str, bytes: &[u8], sig: &[u8]) -> bool {
    use std::fmt::Write;
    let hash = digest::digest(&digest::SHA256, bytes);
    let mut message = format!("BiserOK-windows-x64 {version} ");
    for b in hash.as_ref() {
        if write!(&mut message, "{b:02x}").is_err() {
            return false;
        }
    }
    message.push('\n');
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(message.as_bytes(), sig)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    #[test]
    fn streaming_never_exceeds_limit_or_accepts_truncation() {
        let mut progress = Vec::new();
        let bytes = vec![7u8; 150000];
        let result = read_package(bytes.as_slice(), 150000, Some(150000), |n| progress.push(n));
        assert_eq!(result.ok(), Some(bytes.clone()));
        assert_eq!(progress.last(), Some(&150000));
        assert!(progress.windows(2).all(|pair| pair.first() < pair.last()));
        assert!(read_package(bytes.as_slice(), 149999, None, |_| {}).is_err());
        assert!(read_package(bytes.as_slice(), 200000, Some(150001), |_| {}).is_err());
        assert!(read_package(bytes.as_slice(), 200000, None, |_| {}).is_ok());
    }
    #[test]
    fn only_newer_stable_versions_are_candidates() {
        for text in [
            "0.1.0",
            "0.0.9",
            "1.0.0-beta.1",
            "1.0.0+build",
            "../../file",
            "v1.2.3",
            "",
        ] {
            assert!(candidate(text, "0.1.0").is_none());
        }
        assert!(candidate("0.10.0", "0.9.0").is_some());
    }

    #[test]
    fn signature_binds_version_platform_and_executable() -> Result<(), Box<dyn std::error::Error>> {
        let signer = Ed25519KeyPair::from_seed_unchecked(&[3; 32]).map_err(|_| "test key")?;
        let key = signer.public_key().as_ref();
        let file = b"abc";
        let msg=b"BiserOK-windows-x64 0.2.0 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n";
        let sig = signer.sign(msg);
        assert!(verified(key, "0.2.0", file, sig.as_ref()));
        assert!(!verified(key, "0.2.1", file, sig.as_ref()));
        assert!(!verified(key, "0.2.0", b"bad", sig.as_ref()));
        assert!(!verified(key, "0.2.0", file, &[]));
        assert!(!verified(&[1; 32], "0.2.0", file, sig.as_ref()));
        Ok(())
    }
}
