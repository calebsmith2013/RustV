// SPDX-License-Identifier: GPL-3.0-only
// Exercise the same RustV source that builds the game and editor instruments.
include!("../build/sound.rs");

const FRAMES: usize = 6144;

fn render(kind: u64) -> Vec<u8> {
    let mut output = Vec::with_capacity(9 * 7 * 3 * (4 + 8 * FRAMES));
    for octave in b'0'..=b'8' {
        for key in b"CDEFGAB" {
            for modifier in [b'b', b' ', b'#'] {
                let hz = if modifier == b' ' {
                    rustv::rv_pitch(&[*key, octave])
                } else {
                    rustv::rv_pitch(&[*key, modifier, octave])
                };
                assert!(hz > 0.0);
                output.extend_from_slice(&hz.to_le_bytes());
                let start = output.len();
                output.resize(start + 8 * FRAMES, 0);
                assert!(rustv::rv_add_note(&mut output[start..], kind, hz, 0.65));
                #[cfg(target_endian = "big")]
                for word in output[start..].chunks_exact_mut(4) {
                    word.reverse();
                }
            }
        }
    }
    output
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn samples(kind: u32) -> *const u8 {
    thread_local! {
        static AUDIO: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    AUDIO.with_borrow_mut(|output| {
        *output = render(kind.into());
        output.as_ptr()
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use std::io::Write;
    let kind = std::env::args().nth(1).unwrap().parse().unwrap();
    std::io::stdout().lock().write_all(&render(kind)).unwrap();
}
