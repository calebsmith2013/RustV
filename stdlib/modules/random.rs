pub use super::random_stream::*;
pub use super::seeded::*;
use rand::{Rng, RngCore};
use rustv_std::worker;
use std::sync::Arc;

const MAX_RANDOM_BYTES: u64 = 16 * 1024 * 1024;

/// Generate an unsigned integer from the default random number generator.
pub async fn rv_int() -> u64 {
    rand::random()
}

/// Generate a uniformly distributed integer in `[minimum, maximum)`.
pub async fn rv_int_between(minimum: u64, maximum: u64) -> Result<u64, String> {
    if minimum >= maximum {
        return Err("random integer range must be non-empty".into());
    }
    Ok(rand::thread_rng().gen_range(minimum..maximum))
}

/// Generate up to 16 MiB using the operating system's random number source.
pub async fn rv_bytes(count: u64) -> Result<Arc<[u8]>, String> {
    if count > MAX_RANDOM_BYTES {
        return Err("random byte request exceeds 16 MiB".into());
    }
    let count = usize::try_from(count).map_err(|_| "random byte count is too large")?;
    worker(move || {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(count)
            .map_err(|error| format!("could not allocate random bytes: {error}"))?;
        bytes.resize(count, 0);
        rand::rngs::OsRng
            .try_fill_bytes(&mut bytes)
            .map_err(|error| format!("operating system random source failed: {error}"))?;
        Ok(Arc::from(bytes))
    })
    .await
}
