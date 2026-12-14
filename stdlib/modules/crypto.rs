// SPDX-License-Identifier: GPL-3.0-only
//! Native bindings to the SDK's AWS-LC provider. Keep message authentication,
//! nonce generation, signature checks and key derivation in the provider.
use aws_lc_rs::{
    aead::{Aad, Nonce, RandomizedNonceKey, AES_256_GCM},
    hkdf, hmac, rand,
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519},
};
use rustv_std::worker;
use std::sync::Arc;

pub async fn rv_random_bytes(count: u64) -> Result<Arc<[u8]>, String> {
    if count > 16 * 1024 * 1024 {
        return Err("random byte request exceeds 16 MiB".into());
    }
    worker(move || {
        let mut bytes = vec![0; count as usize];
        rand::fill(&mut bytes).map_err(|_| "random source unavailable")?;
        Ok(Arc::from(bytes))
    })
    .await
}

pub async fn rv_hmac_sha256(key: Arc<[u8]>, data: Arc<[u8]>) -> Arc<[u8]> {
    worker(move || {
        let key = hmac::Key::new(hmac::HMAC_SHA256, &key);
        Arc::from(hmac::sign(&key, &data).as_ref())
    })
    .await
}

pub async fn rv_verify_hmac_sha256(key: Arc<[u8]>, data: Arc<[u8]>, tag: Arc<[u8]>) -> bool {
    worker(move || {
        let key = hmac::Key::new(hmac::HMAC_SHA256, &key);
        hmac::verify(&key, &data, &tag).is_ok()
    })
    .await
}

struct Length(usize);
impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

pub async fn rv_hkdf_sha256(
    secret: Arc<[u8]>,
    salt: Arc<[u8]>,
    context: Arc<[u8]>,
    count: u64,
) -> Result<Arc<[u8]>, String> {
    if !(1..=255 * 32).contains(&count) {
        return Err("HKDF-SHA256 length must be between 1 and 8160 bytes".into());
    }
    worker(move || {
        let salt = if salt.is_empty() {
            hkdf::Salt::none(hkdf::HKDF_SHA256)
        } else {
            hkdf::Salt::new(hkdf::HKDF_SHA256, &salt)
        };
        let prk = salt.extract(&secret);
        let mut key = vec![0; count as usize];
        prk.expand(&[&context], Length(key.len()))
            .and_then(|output| output.fill(&mut key))
            .map_err(|_| "HKDF-SHA256 derivation failed")?;
        Ok(Arc::from(key))
    })
    .await
}

#[derive(Clone)]
pub struct Sealed {
    pub p_nonce: Arc<[u8]>,
    pub p_data: Arc<[u8]>,
}

fn aes_key(bytes: &[u8]) -> Result<RandomizedNonceKey, String> {
    if bytes.len() != 32 {
        return Err("AES-256-GCM needs a 32-byte key".into());
    }
    RandomizedNonceKey::new(&AES_256_GCM, bytes).map_err(|_| "AES-256-GCM unavailable".into())
}

pub async fn rv_seal(
    key: Arc<[u8]>,
    plaintext: Arc<[u8]>,
    associated: Arc<[u8]>,
) -> Result<Sealed, String> {
    worker(move || {
        let key = aes_key(&key)?;
        let mut data = plaintext.to_vec();
        let nonce = key
            .seal_in_place_append_tag(Aad::from(associated), &mut data)
            .map_err(|_| "AES-256-GCM encryption failed")?;
        Ok(Sealed {
            p_nonce: Arc::from(nonce.as_ref().as_slice()),
            p_data: Arc::from(data),
        })
    })
    .await
}

pub async fn rv_open(
    key: Arc<[u8]>,
    nonce: Arc<[u8]>,
    data: Arc<[u8]>,
    associated: Arc<[u8]>,
) -> Result<Arc<[u8]>, String> {
    worker(move || {
        if key.len() != 32 || nonce.len() != 12 || data.len() < 16 {
            return Err("invalid AES-256-GCM key, nonce or tag length".into());
        }
        let key = aes_key(&key)?;
        let nonce = Nonce::try_assume_unique_for_key(&nonce).map_err(|_| "invalid nonce")?;
        let mut data = data.to_vec();
        key.open_in_place(nonce, Aad::from(associated), &mut data)
            .map(|plain| Arc::from(&*plain))
            .map_err(|_| "AES-256-GCM authentication failed".into())
    })
    .await
}

#[derive(Clone)]
pub struct SigningKey(Arc<Ed25519KeyPair>);

pub async fn rv_signing_key() -> Result<SigningKey, String> {
    Ed25519KeyPair::generate()
        .map(|key| SigningKey(Arc::new(key)))
        .map_err(|_| "Ed25519 key generation failed".into())
}

pub async fn rv_signing_key_from_seed(seed: Arc<[u8]>) -> Result<SigningKey, String> {
    if seed.len() != 32 {
        return Err("Ed25519 needs a 32-byte seed".into());
    }
    Ed25519KeyPair::from_seed_unchecked(&seed)
        .map(|key| SigningKey(Arc::new(key)))
        .map_err(|_| "invalid Ed25519 seed".into())
}

pub async fn rv_public_key(key: SigningKey) -> Arc<[u8]> {
    Arc::from(key.0.public_key().as_ref())
}

pub async fn rv_sign(key: SigningKey, data: Arc<[u8]>) -> Result<Arc<[u8]>, String> {
    worker(move || {
        key.0
            .try_sign(&data)
            .map(|signature| Arc::from(signature.as_ref()))
            .map_err(|_| "Ed25519 signing failed".into())
    })
    .await
}

pub async fn rv_verify(public_key: Arc<[u8]>, data: Arc<[u8]>, signature: Arc<[u8]>) -> bool {
    worker(move || {
        UnparsedPublicKey::new(&ED25519, public_key)
            .verify(&data, &signature)
            .is_ok()
    })
    .await
}
