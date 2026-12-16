//! Encrypted storage (XChaCha20-Poly1305).
//!
//! Two on-disk/at-rest formats share the same sealing code:
//!
//! * `VTM2` – the working database. Sealed with a random 32-byte *device key* that the platform
//!   keeps in a protected place (Android Keystore-backed storage). No passcode is asked.
//!   Layout: "VTM2" | nonce (24) | ciphertext+tag
//! * `VTM1` – a portable *backup* file, sealed with a key derived from a password via Argon2id,
//!   so it can be moved between phone and PC. Layout: "VTM1" | salt (16) | nonce (24) | ct+tag
//!
//! The header is authenticated as associated data, so it cannot be tampered with.

use crate::ledger::Ledger;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

const MAGIC_KEY: &[u8; 4] = b"VTM2";
const MAGIC_PASS: &[u8; 4] = b"VTM1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
pub const MIN_PASSWORD_LEN: usize = 6;
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

pub type Key = [u8; 32];

#[derive(Debug)]
pub enum VaultError {
    /// Wrong key/password OR the data was modified/corrupted (deliberately indistinguishable).
    BadKeyOrCorrupt,
    PasswordTooShort,
    Io(std::io::Error),
    Format,
    Random,
    Kdf,
}

impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VaultError::BadKeyOrCorrupt => write!(f, "wrong key/password or corrupted data"),
            VaultError::PasswordTooShort => write!(f, "password too short"),
            VaultError::Io(e) => write!(f, "io error: {e}"),
            VaultError::Format => write!(f, "unrecognised file format"),
            VaultError::Random => write!(f, "secure random source unavailable"),
            VaultError::Kdf => write!(f, "key derivation failed"),
        }
    }
}

impl std::error::Error for VaultError {}

impl From<std::io::Error> for VaultError {
    fn from(e: std::io::Error) -> Self {
        VaultError::Io(e)
    }
}

fn random<const N: usize>() -> Result<[u8; N], VaultError> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).map_err(|_| VaultError::Random)?;
    Ok(b)
}

/// A fresh random device key.
pub fn new_key() -> Result<Key, VaultError> {
    random::<32>()
}

fn derive(password: &str, salt: &[u8; SALT_LEN]) -> Result<Zeroizing<Key>, VaultError> {
    let params = if cfg!(test) {
        Params::new(8, 1, 1, Some(32)).unwrap()
    } else {
        // 19 MiB, 2 passes, 1 lane (OWASP minimum recommendation for Argon2id).
        Params::new(19 * 1024, 2, 1, Some(32)).unwrap()
    };
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|_| VaultError::Kdf)?;
    Ok(key)
}

fn seal(key: &Key, header: &[u8], ledger: &Ledger) -> Result<Vec<u8>, VaultError> {
    let mut plain = serde_json::to_vec(ledger).map_err(|_| VaultError::Format)?;
    let nonce = random::<NONCE_LEN>()?;
    let ct = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad: header })
        .map_err(|_| VaultError::BadKeyOrCorrupt)?;
    plain.zeroize();
    let mut out = Vec::with_capacity(header.len() + NONCE_LEN + ct.len());
    out.extend_from_slice(header);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

fn unseal(key: &Key, header_len: usize, data: &[u8]) -> Result<Ledger, VaultError> {
    if data.len() < header_len + NONCE_LEN + TAG_LEN {
        return Err(VaultError::Format);
    }
    let (header, rest) = data.split_at(header_len);
    let (nonce, ct) = rest.split_at(NONCE_LEN);
    let mut plain = XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad: header })
        .map_err(|_| VaultError::BadKeyOrCorrupt)?;
    let ledger: Result<Ledger, _> = serde_json::from_slice(&plain);
    plain.zeroize();
    let ledger = ledger.map_err(|_| VaultError::Format)?;
    if !ledger.is_consistent() {
        return Err(VaultError::Format);
    }
    Ok(ledger)
}

// ---------------------------------------------------------------- portable backup (password)

/// Encrypt the ledger with a password so it can be exported to another device.
pub fn backup_bytes(password: &str, ledger: &Ledger) -> Result<Vec<u8>, VaultError> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(VaultError::PasswordTooShort);
    }
    let salt = random::<SALT_LEN>()?;
    let key = derive(password, &salt)?;
    let mut header = Vec::with_capacity(4 + SALT_LEN);
    header.extend_from_slice(MAGIC_PASS);
    header.extend_from_slice(&salt);
    seal(&key, &header, ledger)
}

/// Decrypt a backup produced by [`backup_bytes`].
pub fn restore_bytes(bytes: &[u8], password: &str) -> Result<Ledger, VaultError> {
    if bytes.len() as u64 > MAX_FILE_BYTES || bytes.len() < 4 + SALT_LEN || &bytes[..4] != MAGIC_PASS {
        return Err(VaultError::Format);
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&bytes[4..4 + SALT_LEN]);
    let key = derive(password, &salt)?;
    unseal(&key, 4 + SALT_LEN, bytes)
}

// ---------------------------------------------------------------- working database (device key)

pub struct Vault {
    path: PathBuf,
    key: Zeroizing<Key>,
}

impl Vault {
    pub fn exists(path: &Path) -> bool {
        path.is_file()
    }

    /// Create a new database file; refuses to overwrite an existing one.
    pub fn create_with_key(path: &Path, key: &Key, ledger: &Ledger) -> Result<Vault, VaultError> {
        if path.exists() {
            return Err(VaultError::Io(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "vault exists")));
        }
        let v = Vault { path: path.to_path_buf(), key: Zeroizing::new(*key) };
        v.save(ledger)?;
        Ok(v)
    }

    pub fn open_with_key(path: &Path, key: &Key) -> Result<(Vault, Ledger), VaultError> {
        let meta = std::fs::metadata(path)?;
        if meta.len() > MAX_FILE_BYTES {
            return Err(VaultError::Format);
        }
        let data = std::fs::read(path)?;
        if data.len() < 4 || &data[..4] != MAGIC_KEY {
            return Err(VaultError::Format);
        }
        let ledger = unseal(key, 4, &data)?;
        Ok((Vault { path: path.to_path_buf(), key: Zeroizing::new(*key) }, ledger))
    }

    /// Encrypt with a fresh random nonce and replace the file atomically.
    pub fn save(&self, ledger: &Ledger) -> Result<(), VaultError> {
        let out = seal(&self.key, MAGIC_KEY, ledger)?;
        let tmp = self.path.with_extension("tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&out)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::ledger::AccountKind;

    fn tmpdir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("vtm-test-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn sample() -> Ledger {
        let mut l = Ledger::new();
        let c = l.add_account("Cash", AccountKind::Cash, 123_456, None).unwrap();
        l.add_income(c, 1_000, Date::new(2026, 12, 15).unwrap(), "secret-note").unwrap();
        l
    }

    #[test]
    fn device_key_roundtrip_and_no_plaintext_on_disk() {
        let dir = tmpdir("rt");
        let path = dir.join("vtm.vault");
        let key = new_key().unwrap();
        Vault::create_with_key(&path, &key, &sample()).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!raw.windows(11).any(|w| w == b"secret-note"));
        assert!(!raw.windows(4).any(|w| w == b"Cash"));
        let (_v, l) = Vault::open_with_key(&path, &key).unwrap();
        assert_eq!(l.total(), 124_456);
        assert_eq!(l.txs[0].note, "secret-note");
    }

    #[test]
    fn wrong_key_is_rejected() {
        let dir = tmpdir("wk");
        let path = dir.join("vtm.vault");
        Vault::create_with_key(&path, &new_key().unwrap(), &sample()).unwrap();
        assert!(matches!(Vault::open_with_key(&path, &new_key().unwrap()), Err(VaultError::BadKeyOrCorrupt)));
    }

    #[test]
    fn tampering_is_detected() {
        let dir = tmpdir("tamper");
        let path = dir.join("vtm.vault");
        let key = new_key().unwrap();
        Vault::create_with_key(&path, &key, &sample()).unwrap();
        for idx in [1usize, 6, 30, 60] {
            let mut raw = std::fs::read(&path).unwrap();
            raw[idx] ^= 0x01;
            let p2 = dir.join(format!("t{idx}.vault"));
            std::fs::write(&p2, &raw).unwrap();
            assert!(Vault::open_with_key(&p2, &key).is_err(), "byte {idx} tamper not detected");
        }
    }

    #[test]
    fn save_uses_fresh_nonce_and_never_overwrites_on_create() {
        let dir = tmpdir("nonce");
        let path = dir.join("vtm.vault");
        let key = new_key().unwrap();
        let l = sample();
        let v = Vault::create_with_key(&path, &key, &l).unwrap();
        let a = std::fs::read(&path).unwrap();
        v.save(&l).unwrap();
        let b = std::fs::read(&path).unwrap();
        assert_ne!(a[4..4 + NONCE_LEN], b[4..4 + NONCE_LEN]);
        assert!(Vault::create_with_key(&path, &key, &l).is_err());
    }

    #[test]
    fn garbage_file_is_format_error() {
        let dir = tmpdir("gb");
        let path = dir.join("vtm.vault");
        std::fs::write(&path, vec![7u8; 200]).unwrap();
        assert!(matches!(Vault::open_with_key(&path, &new_key().unwrap()), Err(VaultError::Format)));
    }

    #[test]
    fn backup_roundtrip_wrong_password_and_tamper() {
        let l = sample();
        let bytes = backup_bytes("correct horse", &l).unwrap();
        assert!(!bytes.windows(11).any(|w| w == b"secret-note"));
        assert_eq!(restore_bytes(&bytes, "correct horse").unwrap().total(), 124_456);
        assert!(matches!(restore_bytes(&bytes, "wrong horse!"), Err(VaultError::BadKeyOrCorrupt)));
        let mut bad = bytes.clone();
        bad[10] ^= 1;
        assert!(restore_bytes(&bad, "correct horse").is_err());
        assert!(matches!(backup_bytes("123", &l), Err(VaultError::PasswordTooShort)));
        // a device-key database is not a valid backup and vice versa
        assert!(matches!(restore_bytes(b"VTM2xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", "correct horse"), Err(VaultError::Format)));
    }
}
