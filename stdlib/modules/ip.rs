// SPDX-License-Identifier: GPL-3.0-only
//! Numeric addresses shared by the native, playground and Lantern web targets.
#[derive(Clone)]
pub struct Ip {
    pub p_text: String,
    pub p_version: u64,
    pub p_octets: std::sync::Arc<[u8]>,
}

/// Parse only an address literal. No URL guessing or DNS resolution.
pub async fn rv_ip(value: String) -> Option<Ip> {
    use std::net::IpAddr;
    let addr = value.parse::<IpAddr>().ok()?;
    let (version, octets) = match addr {
        IpAddr::V4(a) => (4, a.octets().into()),
        IpAddr::V6(a) => (6, a.octets().into()),
    };
    Some(Ip { p_text: addr.to_string(), p_version: version, p_octets: octets })
}
