// SPDX-License-Identifier: GPL-3.0-only
#[allow(unused, non_snake_case, unused_parens, unused_braces)]
mod clock {
    mod host {
        pub(super) async fn rv_elapsed_clock() -> (u64, u64) {
            // Read both endpoints from the driver polling this future.
            use rustv_std::budget::{now, Instant};
            static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
            let current = now();
            let elapsed = current.saturating_duration_since(*START.get_or_init(|| current));
            (elapsed.as_secs(), elapsed.subsec_nanos().into())
        }

        pub(super) async fn rv_wall_clock() -> Result<(u64, u64), String> {
            let elapsed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?;
            Ok((elapsed.as_secs(), elapsed.subsec_nanos().into()))
        }
    }
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(env!("RUSTV_TIME_RS"));
}
pub use clock::{
    rv_format_rfc3339, rv_format_utc, rv_format_zoned, rv_monotonic_ms, rv_now_rfc3339,
    rv_parse_rfc3339, rv_sleep_ms as rv_sleep, rv_unix_ms, rv_unix_nanos_le, rv_zone_offset,
};
