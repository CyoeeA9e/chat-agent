use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::error::{Result, SdkError};

pub fn parse_public_key(public_key: &str) -> Result<[u8; 32]> {
    let bytes = STANDARD
        .decode(public_key.trim())
        .map_err(|_| SdkError::InvalidPublicKey)?;
    let bytes: [u8; 32] = bytes.try_into().map_err(|_| SdkError::InvalidPublicKey)?;

    VerifyingKey::from_bytes(&bytes).map_err(|_| SdkError::InvalidPublicKey)?;

    Ok(bytes)
}

pub fn normalize_public_key(public_key: &str) -> Result<String> {
    Ok(STANDARD.encode(parse_public_key(public_key)?))
}

pub fn fingerprint_public_key(public_key: &[u8; 32]) -> String {
    let digest = Sha256::digest(public_key);

    hex_lower(&digest)
}

pub fn account_id_from_identity_seed(identity_seed: [u8; 32]) -> String {
    let signing_key = SigningKey::from_bytes(&identity_seed);
    let public_key = VerifyingKey::from(&signing_key).to_bytes();

    fingerprint_public_key(&public_key)
}

pub fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);

    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }

    out
}

#[derive(Debug, Clone)]
pub struct ServerIdentity {
    signing_key: SigningKey,
}

impl ServerIdentity {
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(&seed),
        }
    }

    pub fn public_key_bytes(&self) -> [u8; 32] {
        VerifyingKey::from(&self.signing_key).to_bytes()
    }

    pub fn public_key_base64(&self) -> String {
        STANDARD.encode(self.public_key_bytes())
    }

    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.signing_key.sign(message).to_bytes().to_vec()
    }
}
