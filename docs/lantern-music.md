# Music with Lantern

[Play Moon Garden](index.html#play/garden). Turn on **Sound**, then plant a few flowers. Each row is a note. The light moves one column at a time and plays every flower it passes. Two flowers in the same column make a chord.

![Moon Garden, a grid of five pitches and eight beats with the first column lit](assets/moon-garden.png)

Tap a cell or move with the arrow keys and press Enter. Space pauses the pattern. Press **B** to hear your melody without the bass, **C** to clear the garden or **R** to restore the opening. On a gamepad use the D-pad, south button and Start. For a different sound, open **Tune** and change `INSTRUMENT` from `bell` to `pluck`.

Try the two gold arrows below the grid, **Q** and **E** or the gamepad
shoulders. The flowers slide one column at a time while the bass keeps
playing. Listen to how a note changes when it lands on a different chord.
Use **Tune** to set `TEMPO` to 180 for a slower version.

To make a local copy, run `rustv1 new --lantern --template garden song`.
Use `rustv1 check song` to check your edits. With the Lantern SDK,
`rustv1 run song` opens the music grid.

## Paint a melody

1. Open [Moon Garden](index.html#play/garden) and choose **Melody** below the code. The game pauses while you edit its bass line.
2. Find the first green note, E3. Tap G3 three rows above it in the same column. The score now starts with `E3+G3 ~`. The two outlined notes in column two hold that chord.
3. Choose **bell** under **Voice**, set **Tempo** to 180 and turn on **Loop**. Press **Play**. Listen for a high note against the lower one. Try **− Pitch** to move the whole pattern down a semitone.
4. **Save WAV** downloads one pass in stereo, even with **Loop** on. **Apply & run** puts your edits in the program. Turn on **Sound** in the player to hear them with the flowers.

Use the arrow keys to move through the grid and Space to switch a note on or off. Page Up and Page Down move by an octave. For a silent beat, select its number and choose **Rest**. Use **Hold** to continue the previous beat. Scroll for pitches outside the visible range or type directly in **Score**. **Undo** and **Redo** work across tracks. **Cancel** leaves the source untouched. After applying, use **Undo** below the code to restore the whole program.

The list at the top finds direct `lantern.melody` calls, including imports like `use lantern as art;`. Give it a literal instrument, score and tempo or name them with simple top-level constants. Changing a constant changes all its uses. Moon Garden uses `TEMPO` for both its bass and its clock. Keep the bass at eight beats so they meet at the start of each round. [Loop Lab](index.html#play/loop) has three tapes and expects eight beats at 360 BPM on each.

In a sketch without a melody, **Melody** offers to add a `theme()` function. Choose **+ New melody** to add another. Load the sound before the game loop with `let cue = theme()?;` and play it on a tap as in [Make a door chime](#make-a-door-chime).

## Light the notes as they play

Run **Wind Chimes**, enable sound and open **Melody**. Change the number of beats with **+ Beat** or **− Beat** and try a chord on the last beat. The chimes follow the score at any length. A held note keeps its light. A rest leaves all twelve bars in their original colors.

```rustv playground id=wind-chimes
use std math;
use std music;
use lantern as art;

const SONG = "C4+G4 ~ E4 G4 | D4+A4 ~ B4 .";
const TEMPO = 200;

fn main() -> result<unit> {
    let notes = music.parse(SONG)?;
    let count = option_ok_or(music.beats(notes), "Check the rhythm")?;
    let mut tune = art.melody("bell", SONG, TEMPO)?;
    tune.looping = true;
    let mut room = art.window("Wind Chimes", 216, 112);
    room.audio = true;
    let colors = [0xff9678, 0xffcb78, 0xaedb94, 0x6ae0c5, 0x82baff, 0xc9a9fc];
    art.run(room, art.metronome(TEMPO)?, |page, e, clock| {
        if art.pressed(e, "Escape") { return ok(none()); }
        if e.frame == 0 && e.audio { art.play(e, tune)?; }
        let now = if e.frame == 0 { clock } else { art.advance_beats(clock, e.dt)? };
        let beat = now.beat % count;
        let keys = option_ok_or(music.keys_at(notes, beat), "Missing beat")?;
        art.backdrop(page, 0x191e40, 0x423363)?;
        art.text(page, 14.0, 9.0, 1, "WIND CHIMES", 0xffefce)?;
        art.text(page, 142.0, 9.0, 1, f"BEAT {beat + 1}", 0xffefce)?;
        art.rounded_rect(page, 10.0, 21.0, 196, 5, 2, 0xffc180)?;
        for i in 0..12 {
            let mut lit = false;
            for key in keys if key % 12 == i { lit = true; }
            let x = 20.0 + math.from_int(i * 16);
            let h = 57 - i * 3;
            let y = if lit { 30.0 + 4.0 * math.narrow(now.phase) } else { 36.0 };
            art.line(page, x, 26.0, x, y, 0xbea3c2)?;
            let color = if lit { 0xfff9c5 } else { colors[i / 2] };
            art.rounded_rect(page, x - 5.0, y, 11, h, 5, color)?;
            art.rect(page, x - 3.0, y + 6.0, 2, h - 11, 0xffefda)?;
            if lit { art.circle(page, x, y + math.from_int(h + 6), 2.0, color)?; }
        }
        ok(some(now))
    })
}
```

[`music.parse`](api/music.md) reads the same score that `art.melody` plays. The clock counts from zero. Taking the remainder with `% count` wraps that count back to the start. [`music.keys_at`](api/music.md#follow-a-score) gives the keys sounding on this beat. The twelve bars start on C, so C4 and C5 both light the first bar. Try `C4+E4+G4` to light bars one, five and eight together.

## Make a loop in the browser

[Open Loop Lab](index.html#play/loop). Enable sound, then press **Play** on the cassette. Drag from one numbered beat to another. The orange handles mark the cut, the turquoise bars show its waveform and the white line follows playback. Try another instrument with **Next tape**.

1. Choose tape 02, the bell.
2. Drag from 06 back to 05. The display should read **333 ms**.
3. Press **Save WAV** or S. Choose **Save loop-2-5-6.wav** below the player. The two beats contain 14,700 stereo frames at 44,100 Hz.
4. Drag a new selection and compare it with the downloaded sound. The master recording stays unchanged.

Left and Right move the cut. Up lengthens it and Down shortens it. Space starts or stops playback and N changes tapes. On a gamepad use the D-pad, South to play, West to switch tapes and North to save. A single tap selects one beat. The blank second beat on tape 03 is a rest.

The [program](tutorials/loop_lab.rv) creates each eight-beat master once with `melody`. At 360 beats per minute a beat lasts exactly 7,350 frames. The `select` function converts the two beat boundaries to sample offsets. Limiting a selection to four beats keeps every WAV small enough for the browser editor. To write your own loop, change the eight pitches in `main`. A `~` extends the preceding note and a `.` adds a rest.

On desktop, run `rustv1 run docs/tutorials/loop_lab.rv`. For a machine without audio, append `-- --silent`. Save writes directly to the working directory. Use a scratch directory when playing the [example replay](tutorials/loop_lab.json) on desktop because its final action replaces `loop-2-5-6.wav`.

## Make a door chime

Run this program in the playground or save it as `chime.rv` and run `rustv1 run chime.rv` with the Lantern SDK. Enable sound, focus the canvas and press Space. You can also tap the circle.

```rustv playground id=chime
use lantern;

fn ring(lantern.Frame frame, lantern.Input input, lantern.Sound cue)
        -> result<option<lantern.Sound>> {
    if lantern.pressed(input, "Escape") { return ok(none()); }
    let hit = input.left_pressed || lantern.pressed(input, "Space");
    if hit && input.audio { lantern.play(input, cue)?; }
    lantern.clear(frame, 0x231d43);
    let color = if hit { 0xffefff } else { 0xffc47d };
    lantern.circle(frame, 80.0, 38.0, 22.0, color)?;
    lantern.text(frame, 47.0, 72.0, 1, "TAP TO RING", 0xffedde)?;
    return ok(some(cue));
}

fn main() -> result<unit> {
    let mut window = lantern.window("Door chime", 160, 96);
    window.audio = true;
    let cue = lantern.note("bell", "A4+C#5+E5", 0.4)?;
    return lantern.run(window, cue, ring);
}
```

The game creates the chime once, before its first frame. The callback receives the same `lantern.Sound` every frame. Each call to `lantern.play` starts a new voice, so two taps can ring together.

## Write a melody

Replace the line that creates `cue` with this one.

```rustv
let cue = lantern.melody("pluck", "C4+E4 ~ | . G3", 160)?;
```

The first beat plays C and E together. The second holds them. The third is silent and the last plays G. At 160 beats per minute the four beats take 1.5 seconds.

To play a call and response, try these lines in place of `let cue = ...`
in **Make a door chime**. Change the last note of `reply`, press **Run**
and tap the circle to compare. [Build a list from pieces](language.md#build-a-list-from-pieces)
shows how to make the reply from the original notes.

```rustv
let call = ["C4", "E4", "G4"];
let reply = ["G4", "E4", "C4"];
let score = [..call, ".", "|", ..reply, "~"];
let cue = lantern.melody("pluck", text_join(score, " "), 160)?;
```

| In a score | What you hear |
| --- | --- |
| `C4`, `F#4`, `Bb3` | A letter A to G, optional sharp or flat, then an octave from 0 to 8. `lantern.pitch("A4")?` gives 440 Hz. |
| `C4+E4+G4` | Up to six pitches at once, without spaces. |
| `~` | Extend the previous note, chord or rest for one beat. |
| `.` | One beat of silence. |
| `\|` | A bar for the reader. Leave a space on each side. It takes no time. |

Choose `"sine"` for a plain tone, `"triangle"` for a softer buzz, `"square"` or `"saw"` for an arcade sound, `"bell"` for a ringing tone and `"pluck"` for a short decay. A note lasts 0.01 to 8 seconds. A melody takes 30 to 480 beats per minute, up to 32 seconds and 8,192 bytes of score. `lantern.sound_seconds(cue)` returns the clip length at its original rate.

## Keep the melody in time

The garden stores one chord for each column. Moving the first column
to the end takes one call, `seq.rotated(flowers, 1i64)`. Use `-1i64`
to shift back. Try [rearranging a short score](api/seq.md#rearrange-a-looping-melody).

Start with `lantern.metronome(TEMPO)?` and play column zero immediately.
On following frames, advance the clock by `input.dt`. The small light
above the grid moves with `clock.phase`. When `clock.pulses` is positive,
`clock.beat % 8` selects the next column to play.

A slow frame can cross several beats. [Run a timing experiment](api/lantern.md#keep-time-through-a-long-frame)
to see the count. The garden plays only the newest chord to stay in time
with the backing track. A game that awards points per beat could add
`clock.pulses` to its score instead.

## Place a sound in the scene

Adjust a copy of your sound before playing it. This example puts a quiet, slightly higher version to the right of the player.

```rustv
let mut reply = cue;
reply.gain = 0.4;
reply.pan = 0.75;
reply.rate = 1.25;
let voice = lantern.play(input, reply)?;
```

| Field | Default | Range |
| --- | --- | --- |
| `gain` | 1.0 | 0.0 to 1.0, multiplied by `window.volume` |
| `pan` | 0.0 | −1.0 for left, 0.0 for center, 1.0 for right |
| `rate` | 1.0 | 0.25 to 4.0, changing speed and pitch together |
| `looping` | `false` | Set to `true` to repeat the clip |

Keep the returned `lantern.Voice` in game state to ask `lantern.playing(voice)` or call `lantern.stop(voice)` later. [Moon Garden’s update function](tutorials/garden.rv) starts one bass loop, then stops it on pause or when you switch the bass off. Starting a loop every frame would quickly fill the 32 available voices. Each update accepts up to 64 device commands.

## Bring a recording

[Star Ferry](index.html#play/ferry) uses `lantern.sound(embed_bytes("ferry/horn.wav"))?` to pack a whistle in the final game. See [art and project files](lantern-assets.md) for the browser controls.

Load each recording once with `lantern.sound(wav_bytes)?`. It keeps the source rate and accepts mono or stereo at 8,000 through 192,000 Hz. Use PCM at 8, 16, 24 or 32 bits, 32-bit float, A-law, μ-law, Microsoft ADPCM or IMA ADPCM. A game asset needs one format chunk and one complete, nonempty data chunk. To inspect a recording with SDL’s more tolerant loading rules, use [`sdl.load_wav`](sdl.md#read-and-write-a-wav-recording).

For raw interleaved samples use `lantern.pcm(data, "s16le", 2, 48000)?`. The [RustV-SDL audio converter](sdl.md#convert-recorded-audio) prepares stereo at 44,100 Hz. Prepare recordings before entering the frame loop.

## Trim a clip

Cut the first quarter second from a half-second note. The last line of output gives the number of sample frames in the exported WAV.

```rustv playground id=sound-trim
use lantern;
use std sdl;

fn main() -> result<unit> {
    let note = lantern.note("bell", "E5", 0.5)?;
    let info = lantern.sound_info(note);
    let cut = lantern.sound_slice(note, 0, info.sample_rate / 4)?;
    let peaks = lantern.waveform(cut, 64)?;
    let file = lantern.sound_wav(cut)?;
    print(int_text(list_len(peaks)) + " columns");
    print(int_text(sdl.load_wav(file)?.frames) + " frames");
    return ok(());
}
```

```text
64 columns
11025 frames
```

Each frame holds one sample for each channel. A stereo recording has twice as many samples as frames.

* `lantern.sound_info(sound)` returns a `lantern.SoundInfo` with `sample_rate`, `frames`, `seconds`, `peak` and `rms`. Peak is the largest absolute sample across both channels. The root mean square measures the signal level over the whole clip. Both values use a linear scale.
* `lantern.waveform(sound, columns)?` returns one peak per column, from 1 to 4,096 columns. Short clips can repeat a frame in adjacent columns. Cache the list and draw each bar from the center of a track.
* `lantern.sound_slice(sound, first, end)?` includes `first` and stops before `end`. Use a nonempty range within the clip. The new clip keeps the rate, gain, pan and loop settings. The original stays intact.
* `lantern.sound_wav(sound)?` gives you a stereo PCM16 file at the source sample rate. Analysis and export use the original samples before playback settings take effect.

The editor can export 32,757 frames in a 128 KiB WAV. The conversion accepts up to 1,048,576 frames in a compiled web game and 4,194,304 on desktop. For longer recordings select a shorter range first.

[Send a sound across the harbor](index.html#play/harbor) uses the horn from Star Ferry. It converts the sound a block at a time, then sends the second call to the opposite speaker. See [audio streams and speaker routing](sdl.md#convert-a-recording-in-blocks) for the code behind the effect.

For a tiny effect you can call [`lantern.tone` or `lantern.noise`](lantern.md#give-the-game-a-sound) from an input event. Use [Pocket Bells](index.html#play/bells) to try those calls.

## Layer a sound

Open [Night Line](index.html#play/night) and find the call to `lantern.tone` inside `if event.audio`. Add the next two lines there to give each star a soft click and a lower harmony.

```rustv
lantern.noise(event, 0.025, 0.04, s.count)?;
lantern.tone(event, notes[s.count - 1] * 0.5, 0.36, 0.08)?;
```

All three sounds start together. The short noise fades first and the lower note lasts the longest. Try the example replay twice. A given seed repeats the same noise pattern. The editor and compiled web game mix the samples at 44,100 Hz before sending them to the browser. Keep some headroom when layering sounds. The mixer clips each channel to the range from −1 to 1 after adding all the parts.

## Listen on desktop and the web

* The desktop SDK opens an audio device when `window.audio` is true. For a silent run of Moon Garden use `rustv1 run docs/tutorials/garden.rv -- --silent`. You can still play through a pattern and preview any frame.
* In the [web player](lantern-web.md), select **Enable sound** after opening the page. Browser mute controls playback. `input.audio` still follows the program’s setting. Pausing the player stops scheduled audio. The next update continues the voices from their saved positions.
* The editor limits a byte buffer to 128 KiB and stores up to 24 MiB of decoded sound per run. A compiled game can open up to 32 MiB of WAV data with up to 128 MiB of decoded stereo samples per clip. The native and web players mix stereo at 44,100 Hz.

The [RustV synthesizer](../core/sound.rv) generates each instrument and applies short attack and release ramps. The [music test](../tests/lantern_music.rv) exercises looping, pan, pitch, playback rate and stopping a voice.
