# Write and transpose a melody

Import `std music` to work with note names, chords and rhythms. These
examples run without a speaker. To hear a score, pass its text to
[`lantern.melody`](lantern.md#prepare-notes-and-melodies). Try
[Wind Chimes](../lantern-music.md#light-the-notes-as-they-play)
to light a bar for each note and edit the score in the piano roll.

## Answer a phrase

Play a short phrase, then answer seven semitones higher. Change
`7i64` to `-5i64` for the same reply one octave lower.

```rustv playground
use std music;

fn main() -> result<unit> {
    let call = "C4+E4 ~ | . Bb3";
    let reply = music.transpose(call, 7i64)?;
    print(f"{call} | {reply}");
    ok(())
}
```

```text
C4+E4 ~ | . Bb3 | G4+B4 ~ | . F4
```

### `music.transpose`

Move every pitch by a signed number of semitones. Chords keep their
note order. Rests, holds and bar marks keep their places. The result
uses the spellings from `music.name` and single spaces between words.
A malformed score or a shift outside the supported range gives an
error. The first beat is beat 1 in an error message.

## Find a pitch

A key number is useful when you want to compare two spellings of
the same note. The note below is a whole tone below middle C.

```rustv playground
use std music;

fn main() -> result<unit> {
    if let some(n) = music.key("Bb3") && let some(label) = music.name(n) {
        print(f"{n} {label}");
    }
    if let some(hz) = music.frequency(69) { print(f"{hz:.1} Hz"); }
    ok(())
}
```

```text
58 A#3
440.0 Hz
```

### `music.key`

Return the MIDI key number of a pitch. Use a letter A through G in
either case, an optional `#` or lowercase `b`, then an octave digit
from 0 through 8. Middle C is `C4` or 60. Invalid spellings give
`none()`.

### `music.name`

Return a pitch spelling for keys 11 through 120. Use sharps between
natural notes. At the two ends, `Cb0` and `B#8` keep the octave digit
in range. Other keys give `none()`.

### `music.frequency`

Return the frequency in hertz for a MIDI key from 0 to 127, or
`none()` if the key is larger. Twelve equal steps double the frequency.
Key 69 is A4, tuned to 440 Hz.

## Follow a score

A held note sounds for another beat. A rest uses a beat of its own.
Read the chord on each beat to light up a keyboard, including the
second beat of the held chord.

```rustv playground
use std music;

fn main() -> result<unit> {
    let steps = music.parse("C4+E4 ~ | . G4")?;
    let some(count) = music.beats(steps) else { return err("Invalid rhythm"); };
    print(f"{list_len(steps)} steps over {count} beats");
    for i in 0..count {
        if let some(keys) = music.keys_at(steps, i) {
            print(f"Beat {i + 1} plays {list_len(keys)}");
        }
    }
    ok(())
}
```

```text
3 steps over 4 beats
Beat 1 plays 2
Beat 2 plays 2
Beat 3 plays 0
Beat 4 plays 1
```

### `music.parse`

Read a score of up to 8192 bytes. Separate beats with whitespace.
A note or chord starts a step, `.` starts a rest, and `~` adds one
beat to the preceding step. A separate `|` divides the score into
groups without taking time. Include at least one note, chord or rest.
A leading hold or malformed chord gives an error.

### `music.beats`

Add the step durations. An empty list has zero beats. A zero-length
step or a total that exceeds `int` gives `none()`.

### `music.keys_at`

Look up a zero-based beat. A rest gives `some(list<int>())`. Past
the end you get `none()`. For a loop, use the remainder of a
[beat counter](lantern.md#keep-time-through-a-long-frame) divided by
the number of beats in the score.

## Build a score from steps

Draw out the opening chord, leave room for a breath and end on a
single note. Try changing `2` to `3` to hold the first chord longer.

```rustv playground
use std music;

fn main() -> result<unit> {
    let chord = music.chord("C4+E4+G4")?;
    let score = [
        music.Step(chord, 2),
        music.Step(list<int>(), 1),
        music.Step([72], 1),
    ];
    print(music.format(score)?);
    ok(())
}
```

```text
C4+E4+G4 ~ . C5
```

### `music.chord`

Read one to six pitches joined with `+`. Return the keys in the given
order. An empty pitch, rest, hold or invalid note gives an error.

### `music.Step`

Combine the keys that start together with their length in beats.
Use an empty key list for a rest. A step stores its duration once,
even when the note lasts for many beats.

### `music.format`

Write a nonempty list of steps using spaces between beats and `~`
for each extra beat. The text omits optional bar marks. Invalid keys,
zero durations, chords with more than six notes and scores over 8192
bytes return errors. See [music with Lantern](../lantern-music.md)
to choose an instrument and tempo.
