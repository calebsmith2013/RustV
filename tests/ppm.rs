#![forbid(unsafe_code)]
#![allow(dead_code)]
include!("../bootstrap/runtime.rs");
include!("../bootstrap/texture.rs");

fn decode(data: &[u8]) -> Result<Image, String> {
    Ppm { data, pos: 0 }.decode()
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
