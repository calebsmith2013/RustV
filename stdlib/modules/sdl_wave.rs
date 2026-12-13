// SPDX-License-Identifier: GPL-3.0-only
//! File and allocation boundaries for RustV-SDL's slice-based WAVE codec.
use super::{port, Arc, AudioSpec, Wave, AUDIO_MIB};

fn message(code: u64) -> String {
    String::from_utf8_lossy(port::rv_sdl_wave_message(code)).into_owned()
}

// Use SDL's default hints here. Lantern's stricter playback policy below
// is for packaged game assets, which must contain one complete recording.
pub(super) fn load(data: &[u8]) -> Result<Wave, String> {
    const LIMIT: u64 = 10_000;
    let info = port::rv_sdl_wave_inspect(data, 0, LIMIT);
    if info.p_error != 0 {
        return Err(message(info.p_error));
    }
    let name = match info.p_format {
        0x0008 => "u8",
        0x8010 => "s16le",
        0x9010 => "s16be",
        0x8020 => "s32le",
        0x8120 => "f32le",
        _ => return Err(message(13)),
    };
    let encoding = match info.p_encoding {
        1 => "pcm",
        2 => "ms-adpcm",
        3 => "float",
        6 => "alaw",
        7 => "mulaw",
        17 => "ima-adpcm",
        _ => return Err(message(13)),
    };
    let spec = AudioSpec {
        p_format: name.into(),
        p_channels: info.p_channels,
        p_rate: info.p_rate,
    };
    spec.native()?;
    check_size(info.p_size)?;
    let mut samples = vec![0; info.p_size as usize];
    let code = port::rv_sdl_wave_unpack(&mut samples, data, 0, LIMIT);
    if code != 0 {
        return Err(message(code));
    }
    Ok(Wave {
        p_spec: spec,
        p_frames: info.p_frames,
        p_encoding: encoding.into(),
        p_bits: info.p_bits,
        p_samples: samples.into(),
    })
}

pub fn check_size(size: u64) -> Result<(), String> {
    if size > AUDIO_MIB * 1024 * 1024 {
        return Err(format!(
            "SDL audio input and output are limited to {AUDIO_MIB} MiB each"
        ));
    }
    Ok(())
}

pub(super) fn save(pcm: &[u8], spec: AudioSpec) -> Result<Arc<[u8]>, String> {
    let layout = spec.native()?;
    let size = port::rv_sdl_wave_size(pcm.len() as u64, layout);
    if size == 0 {
        return Err("SDL audio requires complete interleaved sample frames".into());
    }
    check_size(size)?;
    let mut file = vec![0; size as usize];
    if !port::rv_sdl_wave_encode(&mut file, pcm, layout) {
        return Err("Could not encode WAVE samples".into());
    }
    Ok(file.into())
}

// Return stereo f32 bytes at the original rate. The game mixer advances
// through a clip in source frames, even when the output device differs.
pub fn stereo(file: &[u8], max_stereo: usize) -> Result<(u32, Vec<u8>), String> {
    if file.len() > 32 * 1024 * 1024 {
        return Err("Lantern sound expects at most 32 MiB of WAV data".into());
    }
    let info = port::rv_sdl_wave_clip(file);
    if info.p_error != 0 {
        return Err(message(info.p_error));
    }
    if info.p_frames > (max_stereo / 8) as u64 {
        return Err("Decoded WAVE clip exceeds the available sound storage".into());
    }
    let mut stereo = vec![0; info.p_frames as usize * 8];
    let code = port::rv_sdl_wave_stereo(&mut stereo, file);
    if code != 0 {
        return Err(message(code));
    }
    Ok((info.p_rate as u32, stereo))
}
