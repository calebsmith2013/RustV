// Fixture runner for comparing the complete native decoder output.
#![forbid(unsafe_code)]
#![allow(dead_code)]
include!("../../../bootstrap/runtime.rs");
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_texture_adapter.rs"));
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_png_adapter.rs"));

fn main() -> Result<(), String> {
    use std::io::Write;
    let mut data = Vec::new();
    std::io::stdin()
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    let image = png::decode(&data)?;
    if std::env::args().nth(1).as_deref() == Some("--encode") {
        return std::io::stdout()
            .write_all(&png::encode(&image))
            .map_err(|e| e.to_string());
    }
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    for (index, pixel) in image.rgb.chunks_exact(3).enumerate() {
        output
            .write_all(pixel)
            .and_then(|_| output.write_all(&[image.alpha.get(index).copied().unwrap_or(255)]))
            .map_err(|e| e.to_string())?;
    }
    output.flush().map_err(|e| e.to_string())
}
