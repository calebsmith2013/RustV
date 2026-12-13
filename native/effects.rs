// SPDX-License-Identifier: GPL-3.0-only
//! Callback-local commands. Device handles stay on the engine's main thread.
use super::{clips, rv_Input};
use rustv_std::RvList;
use lantern_engine::{Audio, AudioClip, AudioClipCursor, AudioClipPlayback};
#[cfg(not(target_arch = "wasm32"))]
use lantern_engine::EngineControl;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

const MAX_EFFECTS: usize = 64;
const MAX_VOICES: usize = 32;

#[derive(Clone)]
pub struct rv_Sound {
    pub p_gain: f32,
    pub p_pan: f32,
    pub p_rate: f32,
    pub p_looping: bool,
    clip: Arc<AudioClip>,
}

#[derive(Clone)]
pub struct rv_Voice(Arc<AtomicBool>);

pub(super) struct Playback {
    sound: rv_Sound,
    cursor: AudioClipCursor,
    active: rv_Voice,
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.active.0.store(false, Ordering::Relaxed);
    }
}

impl Playback {
    fn playing(&self) -> bool {
        self.active.0.load(Ordering::Relaxed)
    }

    fn mix(&mut self, audio: &mut Audio, dt: f32) -> bool {
        let sound = &self.sound;
        self.playing()
            && audio.mix_clip(
                &sound.clip,
                &mut self.cursor,
                dt,
                AudioClipPlayback {
                    gain: sound.p_gain,
                    pan: sound.p_pan,
                    rate: sound.p_rate,
                    looping: sound.p_looping,
                },
            )
    }
}

enum Effect {
    Tone(f32, f32, f32),
    Noise(f32, f32, u32),
    Play(Playback),
    #[cfg(not(target_arch = "wasm32"))]
    Rumble(f32, f32, u64),
    #[cfg(not(target_arch = "wasm32"))]
    Fullscreen(bool),
    #[cfg(not(target_arch = "wasm32"))]
    Maximized(bool),
    #[cfg(not(target_arch = "wasm32"))]
    Minimize,
    #[cfg(not(target_arch = "wasm32"))]
    Capture(bool),
    #[cfg(all(not(target_arch = "wasm32"), lantern_clipboard))]
    Copy(String),
    TextInput(bool),
}

struct Batch {
    audio: bool,
    voices: usize,
    effects: Vec<Effect>,
}

#[derive(Clone)]
pub(super) struct Commands(Arc<Mutex<Option<Batch>>>);

impl Commands {
    pub(super) fn new(audio: bool, voices: &[Playback]) -> Self {
        Self(Arc::new(Mutex::new(Some(Batch {
            audio,
            voices: voices.iter().filter(|voice| voice.playing()).count(),
            effects: Vec::new(),
        }))))
    }

    fn push(&self, effect: Effect) -> Result<(), String> {
        let mut lock = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let batch = lock
            .as_mut()
            .ok_or("Lantern input belongs to a finished frame")?;
        if batch.effects.len() >= MAX_EFFECTS {
            return Err("Lantern allows at most 64 effects per frame".into());
        }
        if !batch.audio
            && matches!(
                effect,
                Effect::Tone(..) | Effect::Noise(..) | Effect::Play(_)
            )
        {
            return Err("Set window.audio = true to enable Lantern sound".into());
        }
        if matches!(effect, Effect::Play(_)) {
            if batch.voices >= MAX_VOICES {
                return Err("Lantern allows at most 32 simultaneous voices".into());
            }
            batch.voices += 1;
        }
        batch.effects.push(effect);
        Ok(())
    }

    pub(super) fn finish(
        &self,
        success: bool,
        audio: &mut Audio,
        #[cfg(not(target_arch = "wasm32"))] control: &mut EngineControl,
        #[cfg(target_arch = "wasm32")] text_input: &mut bool,
        voices: &mut Vec<Playback>,
        dt: f32,
    ) {
        let batch = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some(batch) = batch.filter(|_| success) else {
            return;
        };
        for effect in batch.effects {
            match effect {
                Effect::Tone(hz, seconds, gain) => audio.tone(hz, seconds, gain),
                Effect::Noise(seconds, gain, seed) => audio.noise_burst(seconds, gain, seed),
                Effect::Play(voice) => voices.push(voice),
                #[cfg(not(target_arch = "wasm32"))]
                Effect::Rumble(left, right, ms) => {
                    control.rumble_gamepad(left, right, Duration::from_millis(ms))
                }
                #[cfg(not(target_arch = "wasm32"))]
                Effect::Fullscreen(enabled) => control.set_fullscreen(enabled),
                #[cfg(not(target_arch = "wasm32"))]
                Effect::Maximized(enabled) => control.set_maximized(enabled),
                #[cfg(not(target_arch = "wasm32"))]
                Effect::Minimize => control.minimize_window(),
                #[cfg(not(target_arch = "wasm32"))]
                Effect::Capture(enabled) => control.set_mouse_capture(enabled),
                #[cfg(all(not(target_arch = "wasm32"), lantern_clipboard))]
                Effect::Copy(text) => control.set_clipboard_text(text),
                #[cfg(not(target_arch = "wasm32"))]
                Effect::TextInput(enabled) => control.set_text_input(enabled),
                #[cfg(target_arch = "wasm32")]
                Effect::TextInput(enabled) => *text_input = enabled,
            }
        }
        voices.retain_mut(|voice| voice.mix(audio, dt));
    }
}

fn check_burst(seconds: f32, gain: f32) -> Result<(), String> {
    if !(0.0..=2.0).contains(&seconds) || !(0.0..=1.0).contains(&gain) {
        return Err("Lantern sound expects 0 to 2 seconds and gain from 0 to 1".into());
    }
    Ok(())
}

pub async fn rv_tone(input: rv_Input, hz: f32, seconds: f32, gain: f32) -> Result<(), String> {
    if !(20.0..=20000.0).contains(&hz) {
        return Err("Lantern tone expects a frequency from 20 to 20000 Hz".into());
    }
    check_burst(seconds, gain)?;
    input.commands.push(Effect::Tone(hz, seconds, gain))
}

pub async fn rv_noise(input: rv_Input, seconds: f32, gain: f32, seed: u64) -> Result<(), String> {
    check_burst(seconds, gain)?;
    input
        .commands
        .push(Effect::Noise(seconds, gain, seed as u32))
}

pub async fn rv_sound(wav: Arc<[u8]>) -> Result<rv_Sound, String> {
    // A 32 MiB mono PCM16 master can need 128 MiB as stereo floats.
    rustv_std::worker(move || from_samples(clips::Clip::wave(&wav, 128 * 1024 * 1024)?)).await
}

fn sound(clip: AudioClip) -> rv_Sound {
    rv_Sound {
        p_gain: 1.0,
        p_pan: 0.0,
        p_rate: 1.0,
        p_looping: false,
        clip: Arc::new(clip),
    }
}

fn from_samples(clip: clips::Clip) -> Result<rv_Sound, String> {
    let samples = clip.stereo.chunks_exact(4)
        .map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]])).collect();
    Ok(sound(AudioClip::from_stereo_samples(clip.rate, samples)?))
}

pub async fn rv_pcm(data: Arc<[u8]>, format: String, channels: u64, rate: u64) -> Result<rv_Sound, String> {
    from_samples(clips::Clip::pcm(data, format, channels, rate).await?)
}

pub async fn rv_pitch(note: String) -> Result<f32, String> {
    clips::pitch(&note)
}

pub async fn rv_note(voice: String, notes: String, seconds: f32) -> Result<rv_Sound, String> {
    rustv_std::worker(move || from_samples(clips::Clip::note(&voice, &notes, seconds)?)).await
}

pub async fn rv_melody(voice: String, pattern: String, bpm: u64) -> Result<rv_Sound, String> {
    rustv_std::worker(move || from_samples(clips::Clip::melody(&voice, &pattern, bpm)?)).await
}

pub async fn rv_sound_seconds(sound: rv_Sound) -> f32 {
    sound.clip.duration_seconds()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct rv_SoundInfo {
    pub p_sample_rate: u64,
    pub p_frames: u64,
    pub p_seconds: f32,
    pub p_peak: f32,
    pub p_rms: f32,
}

pub async fn rv_sound_info(sound: rv_Sound) -> rv_SoundInfo {
    rustv_std::worker(move || rv_SoundInfo {
        p_sample_rate: sound.clip.sample_rate().into(),
        p_frames: sound.clip.frame_count() as u64,
        p_seconds: sound.clip.duration_seconds(),
        p_peak: sound.clip.peak_amplitude(),
        p_rms: sound.clip.rms_amplitude(),
    }).await
}

pub async fn rv_waveform(sound: rv_Sound, columns: u64) -> Result<RvList<f32>, String> {
    let count = clips::columns(columns)?;
    rustv_std::worker(move || {
        let samples = sound.clip.stereo_frames();
        let frames = sound.clip.frame_count();
        let boundary = |i: usize| (i as u64 * frames as u64 / count as u64) as usize;
        let mut peaks = Vec::with_capacity(count);
        for column in 0..count {
            let first = boundary(column);
            let end = boundary(column + 1).max(first + 1);
            let peak = samples[first..end].as_flattened().iter().fold(0.0f32, |v, s| v.max(s.abs()));
            peaks.push(peak);
        }
        Ok(RvList::from_vec(peaks))
    }).await
}

pub async fn rv_sound_slice(mut sound: rv_Sound, first: u64, end: u64) -> Result<rv_Sound, String> {
    let range = clips::range(first, end, sound.clip.frame_count())?;
    rustv_std::worker(move || {
        let samples = sound.clip.stereo_frames()[range].as_flattened();
        let clip = AudioClip::from_stereo_samples(sound.clip.sample_rate(), samples.to_vec())?;
        sound.clip = Arc::new(clip);
        Ok(sound)
    }).await
}

pub async fn rv_sound_wav(sound: rv_Sound) -> Result<Arc<[u8]>, String> {
    let rate = sound.clip.sample_rate();
    // Reject large masters before making an interleaved byte copy.
    clips::check_stereo(sound.clip.frame_count())?;
    let samples = rustv_std::worker(move || {
        sound.clip.stereo_frames().as_flattened().iter().flat_map(|sample| sample.to_ne_bytes()).collect::<Vec<_>>()
    }).await;
    clips::wav(samples.into(), rate).await
}

pub async fn rv_play(input: rv_Input, sound: rv_Sound) -> Result<rv_Voice, String> {
    if !(0.0..=1.0).contains(&sound.p_gain)
        || !(-1.0..=1.0).contains(&sound.p_pan)
        || !(0.25..=4.0).contains(&sound.p_rate)
    {
        return Err("Lantern sound expects gain 0..1, pan -1..1 and rate 0.25..4".into());
    }
    let voice = rv_Voice(Arc::new(AtomicBool::new(true)));
    input.commands.push(Effect::Play(Playback {
        sound,
        cursor: AudioClipCursor::default(),
        active: voice.clone(),
    }))?;
    Ok(voice)
}

pub async fn rv_playing(voice: rv_Voice) -> bool {
    voice.0.load(Ordering::Relaxed)
}

pub async fn rv_stop(voice: rv_Voice) {
    voice.0.store(false, Ordering::Relaxed);
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rv_rumble(input: rv_Input, low: f32, high: f32, ms: u64) -> Result<(), String> {
    if !(0.0..=1.0).contains(&low) || !(0.0..=1.0).contains(&high) || ms > 5000 {
        return Err("Lantern rumble expects strengths from 0 to 1 and up to 5000 ms".into());
    }
    input.commands.push(Effect::Rumble(low, high, ms))
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rv_set_fullscreen(input: rv_Input, enabled: bool) -> Result<(), String> {
    input.commands.push(Effect::Fullscreen(enabled))
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rv_set_maximized(input: rv_Input, enabled: bool) -> Result<(), String> {
    input.commands.push(Effect::Maximized(enabled))
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rv_minimize(input: rv_Input) -> Result<(), String> {
    input.commands.push(Effect::Minimize)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rv_capture_mouse(input: rv_Input, enabled: bool) -> Result<(), String> {
    input.commands.push(Effect::Capture(enabled))
}

pub async fn rv_set_text_input(input: rv_Input, enabled: bool) -> Result<(), String> {
    input.commands.push(Effect::TextInput(enabled))
}

/// Queue a clipboard write only during the user's copy or cut command.
/// Browser and older engine builds leave the selection untouched.
pub async fn rv_copy_selection(input: rv_Input, value: String) -> Result<bool, String> {
    #[cfg(all(not(target_arch = "wasm32"), lantern_clipboard))]
    {
        let down = |key| super::key_is_set(input.down, key);
        let command = down("LeftCtrl") || down("RightCtrl") || down("LeftGui") || down("RightGui");
        let copy = super::key_is_set(input.pressed, "C") || super::key_is_set(input.pressed, "X");
        if !command || !copy || down("LeftAlt") || down("RightAlt") || value.is_empty() {
            return Ok(false);
        }
        if value.contains('\0') {
            return Err("a clipboard selection cannot contain NUL".into());
        }
        input.commands.push(Effect::Copy(value))?;
        Ok(true)
    }
    #[cfg(any(target_arch = "wasm32", not(lantern_clipboard)))]
    {
        let _ = (input, value);
        Ok(false)
    }
}
