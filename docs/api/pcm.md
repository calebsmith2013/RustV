# Process audio samples

Use interleaved, floating-point samples from a decoder or the [WAV module](wav.md). One frame has one sample per channel in channel order. A stereo frame takes two adjacent values. Durations count whole frames so left and right get the same gain. The [RustV source](../../core/pcm.rv) also runs inside synchronous callbacks.

## Prepare a mono clip

This six-frame clip has a different offset in each channel. Remove the offset before mixing, then normalize the level and soften the edges. The original sample list remains available.

```rustv playground
use std pcm;

fn main() -> result<unit> {
    let stereo = [0.5, 0.1, 0.0, -0.2, 0.5, 0.1, 0.0, -0.2, 0.5, 0.1, 0.0, -0.2];
    let centered = pcm.remove_dc(stereo, 2)?;
    let voice = pcm.mono(centered, 2)?;
    let clip = pcm.fade(pcm.normalize(voice), 1, 2, 2)?;
    print(int_text(pcm.frames(clip, 1)?));
    print(f"Peak {pcm.peak(clip):.2}");
    return ok(());
}
```

```text
6
Peak 1.00
```

Try `[0.5; 12]` as the stereo input. Each channel is constant, so subtracting its mean leaves six silent frames. The peak falls to `0.00`.

To save the result at 8 kHz, add `use std wav;` and call `write_bytes("clip.wav", wav.encode_pcm16(8000, 1, clip)?)` in a native program.

### `pcm.frames`

Return the number of complete frames. Zero channels or an incomplete frame returns an error. All channel-aware operations apply these checks, even to an empty clip.

### `pcm.mono`

Take the arithmetic mean of the channels in each frame, accumulating in double precision. An empty input produces an empty list.

### `pcm.peak`

Return the largest absolute sample magnitude. Empty and silent buffers yield zero. NaN samples are skipped and infinity yields infinity.

### `pcm.normalize`

Scale finite, nonzero peaks to one. One gain across all channels preserves their balance. Silence and infinite peaks leave the input unchanged. A NaN sample stays NaN.

### `pcm.remove_dc`

Subtract each channel's own mean. The sum and mean use double precision. This is a whole-clip operation. For a signal with non-finite samples, the affected channel's mean can be non-finite.

### `pcm.fade`

Apply a linear fade-in and fade-out. Zero disables the corresponding fade. Positive lengths are capped at the number of frames. The first frame of an attack and the last frame of a release are silent. A two-frame release gives the last two frames gains of one half and zero. If both fades cover a frame their gains multiply.
