// SPDX-License-Identifier: GPL-3.0-only
// Exercise the same cross-crate import as the color and random adapters.
use rustv_temp::entropy;

#[test]
fn native_entropy_respects_slice_boundaries() {
    for n in [0, 1, 16, 255, 256, 257, 65537] {
        let mut bytes = vec![0x5a; n + 2];
        entropy::fill(&mut bytes[1..=n]).unwrap();
        assert_eq!(bytes[0], 0x5a);
        assert_eq!(bytes[n + 1], 0x5a);
    }
}
