// SPDX-License-Identifier: GPL-3.0-only
//! Reproducible bounded sampling. Clones advance one shared generator.
use byteorder::{ByteOrder, LittleEndian};
use rand::{Rng, SeedableRng};
use rand_hc::Hc128Rng;
use std::sync::{Arc, Mutex};

pub type Generator = Arc<Mutex<Hc128Rng>>;

pub async fn rv_hc128(seed: Option<u64>) -> Result<Generator, String> {
    let rng = match seed {
        Some(value) => {
            let mut bytes = [0u8; 32];
            LittleEndian::write_u64(&mut bytes, value);
            Hc128Rng::from_seed(bytes)
        }
        None => Hc128Rng::from_rng(rand::rngs::OsRng).map_err(|e| e.to_string())?,
    };
    Ok(Arc::new(Mutex::new(rng)))
}

pub async fn rv_below(generator: Generator, upper: u64) -> Result<u64, String> {
    if upper == 0 {
        return Err("random bound must be positive".into());
    }
    Ok(generator
        .lock()
        .map_err(|e| e.to_string())?
        .gen_range(0..upper))
}
