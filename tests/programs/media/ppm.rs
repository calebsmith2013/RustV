#![forbid(unsafe_code)]
#![allow(dead_code)]
include!("../../../bootstrap/runtime.rs");
include!("../../../bootstrap/texture.rs");

fn decode(data: &[u8]) -> Result<Image, String> {
    decode_ppm(data.to_vec())
}

#[test]
fn keeps_binary_whitespace_and_hash_inside_raster() {
    let image = decode(b"P6\n# comment\n2 1\n255\r\n\n #\x00\xff\x09").unwrap();
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(&*image.rgb, b"\n #\x00\xff\x09");
}

#[test]
fn ascii_channels_and_comments() {
    let image = decode(b"P3 1 2 255\n10 # first\n32 35 0 255 9").unwrap();
    assert_eq!(&*image.rgb, b"\n #\x00\xff\x09");
}

#[test]
fn rejects_truncated_oversized_and_invalid_samples() {
    for data in [
        b"P6 1 1 255\nXX".as_slice(),
        b"P3 1 1 255 0 255 256",
        b"P6 16384 16384 255\n",
        b"P3 0 0 255",
        b"P6 1 1 65535\n",
    ] {
        assert!(decode(data).is_err());
    }
}



#[test]
fn respects_the_raster_start_and_stops_at_the_declared_pixel_count() {
    for byte in 0..=u8::MAX {
        let mut file = b"P6\n# header\n+01 1\n255\n".to_vec();
        file.extend([byte, b'#', b'\n', 0, 99]);
        let image = decode(&file).unwrap();
        assert_eq!(&*image.rgb, &[byte, b'#', b'\n']);
        assert!(image.alpha.is_empty());
    }
    let image = decode(b"P3 +1 1 255 #one\n+0 00001 #two\n255 256").unwrap();
    assert_eq!(&*image.rgb, &[0, 1, 255]);
}

#[test]
fn reports_the_first_field_error_without_allocating_missing_pixels() {
    for (data, reason) in [
        (b"P".as_slice(), "unsupported PPM format"),
        (b"P3 #comment", "missing PPM token"),
        (b"P6 1 1 255", "missing PPM raster separator"),
        (b"P6 1 1 255\r\n# ", "truncated PPM raster"),
        (b"P3 + 1 255 0 1 2", "invalid PPM integer"),
        (b"P3 1 1 255 0x1 0 2", "invalid PPM integer"),
        (b"P3 18446744073709551616 1 255", "invalid PPM integer"),
        (b"P3 8192 8192 255 256", "invalid PPM channel"),
        (b"P3 8192 8192 255 0 0", "missing PPM token"),
        (b"P6 8192 8193 255\n", "invalid PPM dimensions"),
    ] {
        assert_eq!(decode(data).err().as_deref(), Some(reason));
    }
    // A 32-bit target rejects the field before interpreting the value.
    let mut file = b"P3 4294967296 1 255".to_vec();
    let input = pixmap::native::Buffer::new(&mut file);
    assert_eq!(pixmap::rv_texture_ppm(input,u32::MAX.into()).err().as_deref(), Some("invalid PPM integer"));
}
