// SPDX-License-Identifier: GPL-3.0-only
//! Exercise the same safe, target-endian byte slices used in the SDK.
use super::rustv::*;

#[test]
fn every_half_value_round_trips() {
    for word in 0..=65535 {
        let number = rv_sdl_from_half(word);
        let quiet = if number.is_nan() { 0x200 } else { 0 };
        assert_eq!(rv_sdl_to_half(number), word | quiet, "{word:04x}");
    }
    // Midpoints round to the nearest even representable half.
    assert_eq!(rv_sdl_to_half(1.0 + 1.0 / 2048.0), 0x3c00);
    assert_eq!(rv_sdl_to_half(1.0 + 3.0 / 2048.0), 0x3c02);
}

#[test]
fn tables_are_static_and_keep_signed_zero() {
    let matrix: &'static [u8] = rv_sdl_color_matrix(12, 1);
    assert_eq!(matrix.len(), 36);
    assert_eq!(&matrix[8..12], &(-0.0f32).to_ne_bytes());
    assert!(rv_sdl_color_matrix(1, 1).is_empty());
    assert_eq!(rv_sdl_color_matrix(7, 9), rv_sdl_color_matrix(6, 9));
    assert_eq!(
        rv_sdl_ycbcr_matrix(2, 576, 8),
        rv_sdl_ycbcr_matrix(6, 10, 8)
    );
    assert_eq!(
        rv_sdl_ycbcr_matrix(2, 577, 8),
        rv_sdl_ycbcr_matrix(1, 10, 8)
    );
    assert!(rv_sdl_ycbcr_matrix(2, 576, 12).is_empty());
    assert!(std::ptr::eq(matrix, rv_sdl_color_matrix(12, 1)));
}

#[test]
fn invalid_spans_leave_output_alone() {
    let mut work = [0; 1088];
    let mut out = [90; 20];
    for (w, h, src, dst, scratch) in [
        (1, 1, 3, 8, 64),
        (1, 1, 4, 7, 64),
        (1, 1, 4, 9, 64),
        (1, 1, 4, 8, 63),
        (u64::MAX, u64::MAX, 4, 8, 64),
        (16384, 16384, 4, 8, 64),
        (0, 1, 0, 0, 64),
    ] {
        assert!(!rv_sdl_convert_pixels(
            &[1; 4][..src],
            &mut out[4..4 + dst],
            w,
            h,
            b"rgba32",
            b"srgb",
            b"rgba64_float",
            b"linear",
            &mut work[..scratch],
            true,
        ));
        assert_eq!(out, [90; 20]);
    }
}

#[test]
fn channels_round_trip_independently_of_scratch_size() {
    let row: Vec<u8> = (0..=255u8)
        .flat_map(|i| [i, i ^ 91, 255 - i, i ^ 128])
        .collect();
    let mut work = [0; 1090];
    let mut last = vec![];
    for n in [64, 1087, 1088] {
        let mut linear = [3; 2050];
        assert!(rv_sdl_convert_pixels(
            &row,
            &mut linear[1..2049],
            16,
            16,
            b"rgba32",
            b"srgb",
            b"rgba64_float",
            b"linear",
            &mut work[1..=n],
            true,
        ));
        assert_eq!((linear[0], linear[2049], work[0], work[1089]), (3, 3, 0, 0));
        if !last.is_empty() {
            assert_eq!(linear.as_slice(), last);
        }
        last = linear.to_vec();
        let mut result = [0; 1024];
        assert!(rv_sdl_convert_pixels(
            &linear[1..2049],
            &mut result,
            16,
            16,
            b"rgba64_float",
            b"linear",
            b"rgba32",
            b"srgb",
            &mut work[1..=n],
            true,
        ));
        assert_eq!(result.as_slice(), row);
    }
}
