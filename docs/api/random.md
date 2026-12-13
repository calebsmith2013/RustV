# Draw random values

Pick a bounded integer, request fresh bytes, or replay a series of draws from a seed. For formatted identifiers, see [IDs](ids.md) and [UUIDs](uuid.md).

## Replay any turn

For a game, choose a seed once and use the turn number as the index.
Draw turn one before turn zero. Each result stays the same even if
another player draws first. These operations work in native programs,
synchronous callbacks, compiled web games and the playground.

```rustv playground
use std random as rng;

fn main() {
    for turn in [1, 0, 1] {
        let roll = option_unwrap_or(rng.below_at(42, turn, 6), 0) + 1;
        let t = rng.unit_at(42, turn);
        print(f"Turn {turn:02}   die {roll}   fraction {t:.4}");
    }
    print(f"{rng.int_at(42, 0):016X}");
}
```

```text
Turn 01   die 1   fraction 0.1599
Turn 00   die 5   fraction 0.7416
Turn 01   die 1   fraction 0.1599
BDD732262FEB6E95
```

### `random.int_at`

Return the 64-bit SplitMix64 value at a zero-based index. Seed and index
can each be any `int`. The generator keeps no state. Use these reproducible
values for games, tests and simulations. Keep secrets out of replay data.

### `random.unit_at`

Return an `f32` from zero up to but excluding one. This uses the high
24 bits of the same draw as `random.int_at`. Multiply by the width of a
scene for a horizontal coordinate.

### `random.below_at`

Return a uniformly bounded draw in `some` or `none()` for a zero limit.
The upper bound is exclusive. The implementation rejects the incomplete
range to avoid the bias of a simple remainder.

## Deal cards without replacement

Use the same seed to reveal one card, deal two and then show the full
deck. The original list stays in order. A weighted choice lets you make
one color more likely without keeping duplicate cards in the list.

```rustv playground
use std random;

fn main() -> result<unit> {
    let deck = ["red", "blue", "pink", "teal", "gold"];
    if let some(first) = random.pick(deck, 42, 0) { print(first); }
    print(text_join(random.sample(deck, 2, 42), " "));
    print(text_join(random.shuffled(deck, 42), " "));
    let i = random.weighted_index([1, 0, 4, 1, 0], 42, 0)?;
    print(deck[i]);
    return ok(());
}
```

```text
teal
teal blue
teal blue pink red gold
pink
```

Set the weights to `[0, 0, 0, 0, 1]`. The last line is now `gold` for any seed. The deal above it stays the same because the weights affect only the final draw.

### `random.pick`

Choose one value by seed and index. Return `none()` for an empty list.
Each draw uses the full list, so two draws can return the same item.

### `random.shuffled`

Return a Fisher–Yates permutation of the input. The same seed gives
the same order, including when the list contains records or sprites.

### `random.sample`

Take the first `count` items of a shuffle without drawing the same
position twice. A count above the list length returns the whole shuffle.
Repeated values at different positions can appear together. A small sample
needs storage proportional to the number requested.

### `random.weighted_index`

Choose a zero-based index in proportion to each integer weight. A zero
weight is never chosen. An empty list, a zero total or a sum that exceeds
`int` gives an error. Use one weight per item in the list you index.

## Grow seamless terrain

Sample a smooth field at fractional coordinates. Moving a short distance
changes the height gradually. Use a tile period for repeating scenery or
combine several layers for a more detailed landscape.

Try [Pocket Peaks](../index.html#play/peaks) to see this in motion. The
[postcard walkthrough](../lantern-sketch.md#send-a-mountain-postcard)
shows how to turn a row of samples into a mountain ridge and reflect it in a lake.

```rustv playground
use std random;

fn main() -> result<unit> {
    let a = random.noise(42, 0.5, 0.75);
    let b = random.tile_noise(42, -0.5, -0.75, 4, 3)?;
    let c = random.fractal_noise(42, 0.5, 0.75, 4)?;
    print(f"{a:.5} {b:.5} {c:.5}");
    if b == random.tile_noise(42, 3.5, 2.25, 4, 3)? { print("same tile"); }
    return ok(());
}
```

```text
0.41507 0.26966 0.43892
same tile
```

Change the final argument of `random.fractal_noise` from `4` to `1`. The first and third numbers now both read `0.41507`. With one layer, both calls sample the same field at the same point.

### `random.noise`

Return smooth two-dimensional value noise between zero and one. Integer
coordinates pick lattice values. A smooth transition between neighbors
has zero slope at each grid line. Pass finite `f32` coordinates.
Nonfinite input gives NaN.

### `random.tile_noise`

Wrap the lattice every `columns` and `rows` cells. This includes
negative coordinates. Each period must be from 1 through 4,294,967,296.
Nonfinite coordinates and invalid periods return an error.

### `random.fractal_noise`

Average 1 to 12 layers of value noise. Each new layer uses the next
seed, doubles the frequency and halves the weight. One layer matches
`random.noise`. Invalid layer counts and nonfinite coordinates return
an error.

## Roll a die and label a sample

Use an exclusive upper bound of seven for a six-sided die. Encode the bytes as hexadecimal when printing them as text.

```rustv
use std random;
use std encoding;

fn main() -> result<unit> {
    print(int_text(random.int_between(1, 7)?));
    print(int_text(random.int()));
    print(encoding.hex(random.bytes(8)?));
    return ok(());
}
```

### `random.int_between`

Draw a uniform integer from `minimum` inclusive to `maximum` exclusive. Equal or reversed bounds return an error.

### `random.int`

Draw a full-width unsigned 64-bit value from the default random number generator. Use `random.int_between` for a uniform draw in a smaller range.

### `random.bytes`

Request up to 16 MiB of random bytes from the operating system. Zero returns an empty buffer. Oversized requests, allocation failure and entropy errors are reported to the caller.

## Replay a sequence

Initialize two generators with the same seed and make the same requests. Each pair below compares equal. Copying one handle instead would advance a shared stream.

```rustv
use std random;

fn main() -> result<unit> {
    let a = random.hc128(some(42))?;
    let b = random.hc128(some(42))?;
    for i in 0..3 {
        let draw = random.below(a, 100)?;
        if draw == random.below(b, 100)? { print(int_text(draw)); }
    }
    return ok(());
}
```

### `random.hc128`

Create a shared HC-128 generator. A supplied seed initializes a reproducible sequence. With `none()`, initialization uses the OS random source and can fail.

### `random.below`

Advance a generator and return an integer from zero up to the exclusive upper bound. An upper bound of zero returns an error.
