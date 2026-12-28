#![forbid(unsafe_code)]
#![allow(dead_code)]
include!("../../../bootstrap/runtime.rs");
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_texture_adapter.rs"));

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

#[test]
fn clone_and_crop_only_replace_the_selected_pixels() {
    let sheet = decode(b"P6 3 2 255\nabcdefghijklmnopqr").unwrap();
    assert!(sheet.alpha.is_empty());
    let tile = [1, 0, 2, 2];
    assert_eq!(sheet.rgba_region(tile).unwrap(), b"def\xffghi\xffmno\xffpqr\xff");
    let mut edit = b"RST\xffUVW\xffXYZ\xff012\xff".to_vec();
    let opaque = sheet.clone().with_rgba_region(tile, &edit).unwrap();
    assert!(opaque.alpha.is_empty());
    assert_eq!(opaque.rgba_pixels().2, b"abc\xffRST\xffUVW\xffjkl\xffXYZ\xff012\xff");
    edit[15] = 0;
    let transparent = opaque.clone().with_rgba_region(tile, &edit).unwrap();
    assert_eq!(transparent.rgba_region(tile).unwrap(), edit);
    assert_eq!(&*transparent.alpha, &[255, 255, 255, 255, 255, 0]);
    let changed = transparent.clone().with_rgba_region([0, 1, 1, 1], &[1, 2, 3, 4]).unwrap();
    assert_eq!(changed.argb_pixels().2[3], 0x04010203);
    assert_eq!(transparent.argb_pixels().2[3], 0xff6a6b6c);
    assert_eq!(&*sheet.rgb_bytes(), b"abcdefghijklmnopqr");
    assert_eq!(block_on(rv_image_pixel(opaque, 2, 1)), 0x303132ff);
    assert_eq!(block_on(rv_image_pixel(transparent, 2, 1)), 0x30313200);
}

#[test]
fn validate_ranges_before_multiplying_or_allocating() {
    let image = Image::from_rgba(1, 1, &[7, 8, 9, 10]).unwrap();
    for rect in [[0, 0, 0, 1], [0, 0, 1, 0], [1, 0, 1, 1], [0, 1, 1, 1],
                 [usize::MAX, 0, 2, 1], [0, usize::MAX, 1, 2], [0, 0, usize::MAX, usize::MAX]] {
        let expected = Some("image region outside the image");
        assert_eq!(image.rgba_region(rect).err().as_deref(), expected);
        assert_eq!(image.clone().with_rgba_region(rect, &[]).err().as_deref(), expected);
    }
    for bytes in [&b"abc"[..], b"abcde"] {
        let expected = Some("expected four bytes per RGBA pixel");
        assert_eq!(image.clone().with_rgba_region([0, 0, 1, 1], bytes).err().as_deref(), expected);
        assert_eq!(Image::from_rgba(1, 1, bytes).err().as_deref(), expected);
    }
    for (w, h) in [(0, 1), (1, 0), (1, 16385), (16385, 1), (16384, 4097), (u64::MAX, u64::MAX)] {
        assert_eq!(Image::from_rgba(w, h, &[]).err().as_deref(), Some("invalid RGBA image dimensions"));
    }
    assert_eq!(Image::rgba_count(4096, 16384), Ok(67108864));
}

#[test]
fn packed_words_and_bytes_round_trip_all_channels() {
    let words: Vec<u64> = (0..=255u32).map(|i| {
        let n = i as u8;
        u32::from_be_bytes([n, !n, n.reverse_bits(), n.rotate_right(1)]) as u64
    }).collect();
    let bytes: Vec<_> = words.iter().flat_map(|&p| (p as u32).to_be_bytes()).collect();
    let image = block_on(rv_image_from_pixels(16, 16, RvList::new(words.clone()))).unwrap();
    let other = block_on(rv_image_rgba(16, 16, Arc::from(bytes.clone()))).unwrap();
    assert_eq!(image.dimensions(), (16, 16));
    assert_eq!(&*block_on(rv_image_bytes(image.clone())), &bytes);
    assert_eq!(image.rgba_pixels(), other.rgba_pixels());
    let argb = image.argb_pixels().2;
    for (i, &word) in words.iter().enumerate() {
        assert_eq!(argb[i], (word as u32).rotate_right(8));
        assert_eq!(block_on(rv_image_pixel(image.clone(), i as u64 % 16, i as u64 / 16)), word);
    }
    let bad = |values| block_on(rv_image_from_pixels(2, 1, RvList::new(values))).err().unwrap();
    assert_eq!(bad(vec![0]), "expected one RGBA value per pixel");
    assert_eq!(bad(vec![0, 0x100000000]), "expected RGBA pixels in 0xRRGGBBAA form");
}

#[test]
#[should_panic(expected = "pixel outside image")]
fn reject_pixel_address_overflow() {
    let image = Image::from_rgba(1, 1, &[7, 8, 9, 10]).unwrap();
    block_on(rv_image_pixel(image, u64::MAX, 1));
}
