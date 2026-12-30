use ring::{digest, signature};
use semver::Version;

#[cfg(all(windows, target_arch = "x86_64"))]
pub mod windows;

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
