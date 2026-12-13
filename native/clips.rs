// SPDX-License-Identifier: GPL-3.0-only
//! Common clip creation for the native SDK, compiled web player and playground.
#[cfg(target_arch = "wasm32")]
use crate::sdl;
#[cfg(not(target_arch = "wasm32"))]
use rustv_modules::sdl;
use std::sync::Arc;

mod generated {
    include!("../build/sound.rs");
}

pub(super) use generated::rustv as sound;

const RATE: u32 = 44_100;
const MAX_FRAMES: usize = 32 * RATE as usize;

pub(super) fn columns(n: u64) -> Result<usize, String> {
    if !(1..=4096).contains(&n) {
        return Err("Lantern waveform needs 1 to 4096 columns".into());
    }
    Ok(n as usize)
}

pub(super) fn range(first: u64, end: u64, frames: usize) -> Result<std::ops::Range<usize>, String> {
    if first >= end || end > frames as u64 {
        return Err("Lantern sound slice needs a nonempty frame range within the clip".into());
    }
    Ok(first as usize..end as usize)
}

pub(super) fn check_stereo(frames: usize) -> Result<(), String> {
    sdl::wave::check_size(frames as u64 * 8)
}

pub(super) async fn wav(stereo: Arc<[u8]>, rate: u32) -> Result<Arc<[u8]>, String> {
    let native = if cfg!(target_endian = "little") { "f32le" } else { "f32be" };
    let from = sdl::rv_audio_spec(native.into(), 2, rate.into()).await?;
    let to = sdl::rv_audio_spec("s16le".into(), 2, rate.into()).await?;
    let samples = sdl::rv_convert_audio(stereo, from, to.clone()).await?;
    sdl::rv_save_wav(samples, to).await
}

pub(super) struct Clip {
    pub rate: u32,
    pub stereo: Vec<u8>,
}

impl Clip {
    fn empty(frames: usize) -> Result<Self, String> {
        if !(1..=MAX_FRAMES).contains(&frames) {
            return Err("Lantern music expects a duration from one sample to 32 seconds".into());
        }
        Ok(Self {
            rate: RATE,
            stereo: vec![0; frames * 8],
        })
    }

    pub(super) fn wave(file: &[u8], limit: usize) -> Result<Self, String> {
        let (rate, stereo) = sdl::wave::stereo(file, limit)?;
        Ok(Self { rate, stereo })
    }

    pub(super) async fn pcm(
        data: Arc<[u8]>,
        format: String,
        channels: u64,
        rate: u64,
    ) -> Result<Self, String> {
        let from = sdl::rv_audio_spec(format, channels, rate).await?;
        let target = if cfg!(target_endian = "little") {
            "f32le"
        } else {
            "f32be"
        };
        let to = sdl::rv_audio_spec(target.into(), 2, RATE.into()).await?;
        let data = sdl::rv_convert_audio(data, from, to).await?;
        if data.is_empty() {
            return Err("Lantern PCM requires at least one complete frame".into());
        }
        let mut stereo = data.to_vec();
        for bytes in stereo.chunks_exact_mut(4) {
            let sample = f32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if !sample.is_finite() {
                return Err("Lantern PCM contains a non-finite sample".into());
            }
            bytes.copy_from_slice(&sample.clamp(-1.0, 1.0).to_ne_bytes());
        }
        Ok(Self { rate: RATE, stereo })
    }

    pub(super) fn note(voice: &str, notes: &str, seconds: f32) -> Result<Self, String> {
        let instrument = timbre(voice)?;
        if !(0.01..=8.0).contains(&seconds) {
            return Err("Lantern note duration must be from 0.01 to 8 seconds".into());
        }
        let mut clip = Self::empty((seconds * RATE as f32).round() as usize)?;
        chord(&mut clip.stereo, instrument, notes)?;
        Ok(clip)
    }

    pub(super) fn melody(voice: &str, pattern: &str, bpm: u64) -> Result<Self, String> {
        let instrument = timbre(voice)?;
        if !(30..=480).contains(&bpm) {
            return Err("Lantern melody expects 30 to 480 beats per minute".into());
        }
        if pattern.len() > 8192 {
            return Err("Lantern melody is limited to 8192 bytes".into());
        }
        let steps: Vec<_> = pattern.split_whitespace().filter(|s| *s != "|").collect();
        if steps.is_empty() || steps[0] == "~" {
            return Err("Start a melody with a note, chord or rest".into());
        }
        // Round each absolute beat boundary once. Rounding the beat length
        // instead would accumulate an audible drift on repeated loops.
        let frame = |step: usize| ((step as u64 * 60 * u64::from(RATE) + bpm / 2) / bpm) as usize;
        let mut clip = Self::empty(frame(steps.len()))?;
        let mut at = 0;
        while at < steps.len() {
            let mut next = at + 1;
            while steps.get(next) == Some(&"~") {
                next += 1;
            }
            if steps[at] != "." {
                chord(
                    &mut clip.stereo[frame(at) * 8..frame(next) * 8],
                    instrument,
                    steps[at],
                )
                .map_err(|e| format!("Beat {}. {e}", at + 1))?;
            }
            at = next;
        }
        Ok(clip)
    }
}

pub(super) fn pitch(name: &str) -> Result<f32, String> {
    let hz = sound::rv_pitch(name.as_bytes());
    if hz == 0.0 {
        Err("Expected a pitch such as C4, F#4 or Bb3 with an octave from 0 to 8".into())
    } else {
        Ok(hz)
    }
}

fn timbre(name: &str) -> Result<u64, String> {
    match name {
        "sine" => Ok(1),
        "triangle" => Ok(2),
        "square" => Ok(3),
        "saw" => Ok(4),
        "bell" => Ok(5),
        "pluck" => Ok(6),
        _ => Err("Choose sine, triangle, square, saw, bell or pluck".into()),
    }
}

fn chord(out: &mut [u8], instrument: u64, notes: &str) -> Result<(), String> {
    if notes.len() > 23 {
        return Err("A Lantern chord holds up to six pitches joined with +".into());
    }
    let pitches: Vec<_> = notes.split('+').map(pitch).collect::<Result<_, _>>()?;
    if pitches.len() > 6 {
        return Err("A Lantern chord holds up to six pitches joined with +".into());
    }
    let gain = 0.65 / pitches.len() as f32;
    for hz in pitches {
        if !sound::rv_add_note(out, instrument, hz, gain) {
            return Err("Could not synthesize this Lantern note".into());
        }
    }
    Ok(())
}
