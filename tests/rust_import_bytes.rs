// SPDX-License-Identifier: GPL-3.0-only
// Selected unchanged functions from Gitbox ac2fcf9.
fn skip_json_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    index
}

fn json_string_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut index = start + 1;
    let mut escaped = false;
    while let Some(byte) = bytes.get(index) {
        if escaped {
            escaped = false;
        } else if *byte == b'\\' {
            escaped = true;
        } else if *byte == b'"' {
            return Some(index + 1);
        }
        index += 1;
    }
    None
}

fn json_value_end(bytes: &[u8], start: usize) -> Option<usize> {
    match *bytes.get(start)? {
        b'"' => json_string_end(bytes, start),
        b'{' | b'[' => {
            let opening = bytes[start];
            let closing = if opening == b'{' { b'}' } else { b']' };
            let mut depth = 0usize;
            let mut index = start;
            while let Some(byte) = bytes.get(index) {
                if *byte == b'"' {
                    index = json_string_end(bytes, index)?;
                    continue;
                }
                if *byte == opening {
                    depth += 1;
                } else if *byte == closing {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(index + 1);
                    }
                }
                index += 1;
            }
            None
        }
        _ => {
            let mut index = start;
            while let Some(byte) = bytes.get(index) {
                if matches!(byte, b',' | b'}' | b']') || byte.is_ascii_whitespace() {
                    break;
                }
                index += 1;
            }
            (index > start).then_some(index)
        }
    }
}

fn is_training_text(content: &[u8]) -> bool {
    std::str::from_utf8(content).is_ok()
        && !content.iter().any(|byte| {
            *byte == 0 || *byte < b'\t' || (*byte > b'\r' && *byte < b' ') || *byte == 0x7f
        })
}

fn is_git_lfs_pointer(content: &[u8]) -> bool {
    content.starts_with(b"version https://git-lfs.github.com/spec/v1\n")
        && content
            .windows(b"oid sha256:".len())
            .any(|window| window == b"oid sha256:")
}

fn binary_format_hint(path: &str, content: &[u8]) -> &'static str {
    let filename = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if content
        .get(0x78..0x80)
        .is_some_and(|magic| magic == [0x1c, 0x5f, 0x00, 0x00, 0xf5, 0xc1, 0xf5, 0xc1])
    {
        "Windows Common Log File System (CLFS) base log"
    } else if (filename.contains("fstxlogcontainer") || filename.contains("fstxktmlogcontainer"))
        && content.starts_with(&[0x15, 0x00, 0x01, 0x00])
    {
        "Windows Common Log File System (CLFS) container"
    } else if content.starts_with(b"LOGG") && filename.ends_with(".blf") {
        "Vector Binary Logging Format (BLF)"
    } else if content.starts_with(b"\x7fELF") {
        "ELF executable/object"
    } else if content.starts_with(b"MZ") {
        "DOS/Windows executable"
    } else if content.starts_with(b"\0asm") {
        "WebAssembly module"
    } else if content.starts_with(b"\xca\xfe\xba\xbe") {
        "Java class"
    } else if content.starts_with(b"SQLite format 3\0") {
        "SQLite database"
    } else if content.iter().all(|byte| *byte == 0) {
        "zero-filled binary artifact"
    } else {
        "unknown binary artifact"
    }
}

fn binary_synopsis_language(path: &str, content: &[u8]) -> &'static str {
    if binary_format_hint(path, content).contains("CLFS") {
        "Windows CLFS binary synopsis"
    } else {
        "Binary artifact synopsis"
    }
}
