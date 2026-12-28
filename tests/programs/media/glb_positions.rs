#![forbid(unsafe_code)]
#![allow(dead_code)]
include!("../../../bootstrap/runtime.rs");
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_texture_adapter.rs"));
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_png_adapter.rs"));
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_glb_adapter.rs"));

fn main() -> Result<(), String> {
    use std::io::Write;
    let path = std::env::args().nth(1).ok_or("expected GLB path")?;
    let model = glb::parse(std::fs::read(path).map_err(|e| e.to_string())?)?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    if std::env::args().nth(2).as_deref() == Some("--uv-set") {
        let set = model.base_uv_set(0, 0).ok_or("missing UV set")?;
        return writeln!(out, "{set}").map_err(|e| e.to_string());
    }
    if std::env::args().nth(2).as_deref() == Some("--base-image") {
        let image = model.base_image(0, 0)?;
        for (i, rgb) in image.rgb.chunks_exact(3).enumerate() {
            out.write_all(rgb)
                .and_then(|_| out.write_all(&[image.alpha.get(i).copied().unwrap_or(255)]))
                .map_err(|e| e.to_string())?;
        }
        return out.flush().map_err(|e| e.to_string());
    }
    if std::env::args().nth(2).as_deref() == Some("--indices") {
        for i in 0..model.index_count(0, 0) {
            out.write_all(&(model.index(0, 0, i) as u32).to_le_bytes())
                .map_err(|e| e.to_string())?;
        }
        return out.flush().map_err(|e| e.to_string());
    }
    if std::env::args().nth(2).as_deref() == Some("--channels") {
        for i in 0..model.count(0, 0) {
            for (set, channels) in [(0, 2), (1, 2), (2, 4)] {
                for axis in 0..channels {
                    out.write_all(&model.channel(0, 0, i, set, axis).to_le_bytes())
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        return out.flush().map_err(|e| e.to_string());
    }
    for vertex in 0..model.count(0, 0) {
        for axis in 0..3 {
            out.write_all(&model.position(0, 0, vertex, axis).to_le_bytes())
                .map_err(|e| e.to_string())?;
        }
    }
    out.flush().map_err(|e| e.to_string())
}
