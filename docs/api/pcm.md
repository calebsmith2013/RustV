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

## Find a note

Generate a short sine wave at concert A. With 64 samples at 7,040 Hz, each step along the spectrum is 110 Hz. Bin 4 represents 440 Hz. A mono signal with amplitude 1 at that exact frequency should give level 1 there.

```rustv playground
use std pcm;

fn main() -> result<unit> {
    let note = pcm.tone(440.0, 7040, 64)?;
    let levels = pcm.spectrum(note)?;
    if let some(hz) = pcm.dominant_frequency(note, 7040)? {
        print(f"Strongest note {hz:.0} Hz");
    }
    print(f"Level at bin 4 is {levels[4]:.2}");
    return ok(());
}
```

```text
Strongest note 440 Hz
Level at bin 4 is 1.00
```

### `pcm.tone`

Generate `count` mono samples of a sine wave starting at phase zero. The sample rate must be positive and the frequency must be finite, between zero and half the sample rate inclusive. Both endpoints give silence. A call can generate up to 16,777,216 samples. Apply `fade` to soften a sudden start or stop.

### `pcm.spectrum`

Return the one-sided amplitudes of a mono clip. For `n` samples the list has `n / 2 + 1` values. Bin `k` measures `k * sample_rate / n` Hz. The first bin is the magnitude of the average. For even lengths the last bin measures half the sample rate. Interior bins combine the positive and negative frequency contributions. The same length and sample checks as `fft` apply.

### `pcm.dominant_frequency`

Find the frequency of the strongest nonzero bin, ignoring the average. Equal peaks choose the lower bin. Returns `none()` for silence or a constant signal. The sample rate must be positive. The result picks a bin center. It cannot distinguish two notes within one bin.

## Follow a changing sound

A spectrogram collects spectra at regular intervals. Each row represents one window of audio. Use the row number times the hop length to find the first sample in that row. Here the first and last rows each cover a different note. The middle row overlaps both.

```rustv playground
use std pcm;

fn main() -> result<unit> {
    let low = pcm.tone(200.0, 3200, 32)?;
    let high = pcm.tone(600.0, 3200, 32)?;
    let song = [..low, ..high];
    let windowed = pcm.hann(low);
    print(f"Window starts at {windowed[0]:.1}");
    let rows = pcm.spectrogram(song, 32, 16)?;
    print(f"{list_len(rows)} windows");
    print(f"First 200 Hz level {rows[0][2]:.2}");
    print(f"Last 600 Hz level {rows[2][6]:.2}");
    return ok(());
}
```

```text
Window starts at 0.0
3 windows
First 200 Hz level 1.00
Last 600 Hz level 1.00
```

### `pcm.hann`

Multiply samples by a periodic Hann window to reduce leakage into distant frequencies. The first weight is zero. With an even length, two windows that overlap by half add to a weight of one in their overlap. Empty and single-sample inputs pass through.

### `pcm.spectrogram`

Analyze complete windows of mono samples with a periodic Hann window and compensate for its mean gain. Supply a power-of-two window length from 2 through 1,048,576 and a positive hop measured in samples. A short final window is skipped. A result above 1,048,576 bins in total returns an error. Shorten the clip or increase the hop to process more audio in one call.

## Recover the original samples

The fast Fourier transform (FFT) keeps phase as well as amplitude. Transform a pulse, remove its constant component by replacing bin zero, then reconstruct it. Use `transform` for a complex-valued input or output.

```rustv playground
use std pcm;

fn main() -> result<unit> {
    let mut bins = pcm.fft([1.0, 0.0, 0.0, 0.0])?;
    bins[0] = pcm.Bin(0f64, 0f64);
    let pulse = pcm.ifft(bins)?;
    print(f"{pulse[0]:.2} {pulse[1]:.2}");
    let complex = pcm.transform(bins, true)?;
    print(f"Real part {complex[0].real:.2}");
    return ok(());
}
```

```text
0.75 -0.25
Real part 0.75
```

### `pcm.Bin`

Construct a [complex value](../api-types.md#pcmbin) from two double-precision components.

### `pcm.fft`

Transform a real mono clip into a full list of complex bins. Use a power of two from 1 through 1,048,576 finite samples. The forward transform uses a negative angle and no scaling. For real input, bin `n - k` is the complex conjugate of bin `k` for `0 < k < n`.

### `pcm.ifft`

Apply the inverse transform and return its real components as `f32` samples. Keep conjugate pairs in sync when editing a real signal. An out-of-range sample returns an error.

### `pcm.transform`

Apply a radix-2 FFT to complex values. Set `inverse` to `true` to reverse the sign of the angle and divide by the signal length. Both directions use the same length limits as `fft` and require finite input and output.
