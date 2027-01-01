use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use ssh_key::{Algorithm, HashAlg, LineEnding, PrivateKey};
use subtle::ConstantTimeEq;
use thiserror::Error;
use zeroize::{Zeroize, ZeroizeOnDrop};

type HmacSha256 = Hmac<Sha256>;

pub const KEY_LEN: usize = 32;
pub const TOKEN_LEN: usize = 32;
pub const AEAD_NONCE_LEN: usize = 24;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("random number generation failed")]
    Random,
    #[error("invalid key encoding")]
    InvalidKey,
    #[error("secret encryption failed")]
    Encrypt,
    #[error("secret decryption failed")]
    Decrypt,
    #[error("invalid base64")]
    Base64,
    #[error("ssh key generation failed: {0}")]
    SshKey(String),
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SecretBytes(Vec<u8>);

impl SecretBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretBytes([REDACTED])")
    }
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString([REDACTED])")
    }
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).map_err(|_| CryptoError::Random)?;
    Ok(out)
}

pub fn random_token() -> Result<(Vec<u8>, String), CryptoError> {
    let bytes = random_bytes::<TOKEN_LEN>()?.to_vec();
    let encoded = URL_SAFE_NO_PAD.encode(&bytes);
    Ok((bytes, encoded))
}

pub fn b64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn b64url_decode(s: &str) -> Result<Vec<u8>, CryptoError> {
    URL_SAFE_NO_PAD.decode(s).map_err(|_| CryptoError::Base64)
}

pub fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac =
        <HmacSha256 as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().into()
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.ct_eq(b).into()
}

pub fn generate_key() -> Result<String, CryptoError> {
    let key = random_bytes::<KEY_LEN>()?;
    Ok(b64url(&key))
}

pub fn decode_key(encoded: &str) -> Result<[u8; KEY_LEN], CryptoError> {
    let trimmed = encoded.trim();
    let raw = if trimmed.len() == KEY_LEN * 2 {
        hex::decode(trimmed).map_err(|_| CryptoError::InvalidKey)?
    } else {
        URL_SAFE_NO_PAD
            .decode(trimmed)
            .or_else(|_| STANDARD.decode(trimmed))
            .map_err(|_| CryptoError::InvalidKey)?
    };
    if raw.len() != KEY_LEN {
        return Err(CryptoError::InvalidKey);
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&raw);
    Ok(key)
}

pub fn derive_subkey(master: &[u8; KEY_LEN], label: &[u8]) -> Result<[u8; KEY_LEN], CryptoError> {
    let hk = hkdf::Hkdf::<Sha256>::new(None, master);
    let mut out = [0u8; KEY_LEN];
    hk.expand(label, &mut out)
        .map_err(|_| CryptoError::InvalidKey)?;
    Ok(out)
}

pub fn seal(key: &[u8; KEY_LEN], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let nonce_bytes = random_bytes::<AEAD_NONCE_LEN>()?;
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| CryptoError::InvalidKey)?;
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Encrypt)?;
    let mut out = Vec::with_capacity(AEAD_NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn open(
    key: &[u8; KEY_LEN],
    aad: &[u8],
    sealed: &[u8],
) -> Result<SecretBytes, CryptoError> {
    if sealed.len() < AEAD_NONCE_LEN + 16 {
        return Err(CryptoError::Decrypt);
    }
    let (nonce_bytes, ciphertext) = sealed.split_at(AEAD_NONCE_LEN);
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| CryptoError::InvalidKey)?;
    let plaintext = cipher
        .decrypt(
            XNonce::from_slice(nonce_bytes),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Decrypt)?;
    Ok(SecretBytes::new(plaintext))
}

pub fn password_aad(purpose: &str, id: &str) -> Vec<u8> {
    format!("plaintranslation:v1:{purpose}:{id}").into_bytes()
}

pub struct GeneratedSshKey {
    pub private_openssh: SecretString,
    pub public_openssh: String,
    pub fingerprint_sha256: String,
}

pub fn generate_ed25519_ssh_key() -> Result<GeneratedSshKey, CryptoError> {
    let mut rng = ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng);
    let private = PrivateKey::random(&mut rng, Algorithm::Ed25519)
        .map_err(|e| CryptoError::SshKey(e.to_string()))?;
    let openssh = private
        .to_openssh(LineEnding::LF)
        .map_err(|e| CryptoError::SshKey(e.to_string()))?;
    let public = private
        .public_key()
        .to_openssh()
        .map_err(|e| CryptoError::SshKey(e.to_string()))?;
    let fingerprint = private
        .public_key()
        .fingerprint(HashAlg::Sha256)
        .to_string();
    Ok(GeneratedSshKey {
        private_openssh: SecretString::new(openssh.to_string()),
        public_openssh: public,
        fingerprint_sha256: fingerprint,
    })
}
