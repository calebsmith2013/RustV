// SPDX-License-Identifier: GPL-3.0-only
// Included only in the build-local WebAssembly copy of LanternEngine.
// Expose the same per-update mixer queue as a native audio device consumes.
pub fn rustv_audio_begin(audio: &mut Audio, seconds: f32) {
    audio.clear_queue();
    audio.begin_update(seconds);
}

pub fn rustv_audio_samples(audio: &mut Audio) -> &[f32] {
    audio.drain()
}
