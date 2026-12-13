# Play a WAV file

Send an audio file to the default output device from a command-line program. Use the [WAV guide](wav.md) to create a recording or inspect its sample rate.

## Wait for a sound to finish

Save a playable WAV file as `chime.wav` in the working directory. This call waits for playback. To keep a UI responsive, move playback into a separate task and report any failure there.

```rustv
use std audio;

fn main() -> result<unit> {
    audio.play_wav(path("chime.wav"))?;
    print("Playback finished");
    return ok(());
}
```

### `audio.play_wav`

Open a WAV file and play it through the default audio output. The result reports file, decoder or device failures. A successful return means playback has finished.
