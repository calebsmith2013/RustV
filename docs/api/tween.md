# Animate a value or sample a curve

Import `use std tween;` to move a sprite, change a meter or sample a time series. Supply the time yourself. In a [Lantern sketch](../lantern.md), `event.elapsed` starts at zero and advances in seconds. These functions also work without a display. The [module is written in RustV](../../core/tween/tween.rv).

## Change the range of a measurement

A thermometer travels from 80 to 20 pixels as the temperature rises from 10 to 30 degrees. Use `progress` to find the fraction, then `lerp` to interpolate. Combine both steps with `remap`.

```rustv playground
use std tween;

fn main() {
    let fraction = tween.progress(10.0, 30.0, 15.0);
    print(f32_text(fraction));
    print(f32_text(tween.lerp(80.0, 20.0, fraction)));
    print(f32_text(tween.remap(35.0, 10.0, 30.0, 80.0, 20.0)));
}
```

```text
0.25
65.0
20.0
```

Set the temperature in `tween.progress` to `20.0`. At the halfway point the first two lines become `0.5` and `50.0`. The separate `35.0` reading still lands at the top of the scale.

### `tween.progress`

Return the fraction of the distance from start to end, limited to 0 through 1. Reversed limits count down. Equal limits give a step from zero to one at the shared value.

### `tween.lerp`

Interpolate linearly between two numbers. Zero returns the start and one returns the end. Values outside that interval extend the line, which lets an easing curve overshoot. When both endpoints equal the same finite value, every finite amount returns that value.

### `tween.remap`

Convert a measurement from one interval to another. The input is limited to its interval. Both intervals can run in either direction.

## Loop, reverse and ease a motion

Each unit of phase is one trip. Here the trip takes two seconds. Smooth a reversing motion so it comes to rest briefly at both ends. Pass any one-argument easing function to `seq.map` to sample the curve.

```rustv playground
use std tween;
use std seq;

fn main() {
    let phase = 2.5 / 2.0;
    print(f32_text(tween.repeat(phase)));
    let back = tween.ping_pong(phase);
    print(f32_text(tween.smooth(back)));
    let samples = seq.map([0.0, 0.5, 1.0], tween.smoother);
    print(f32_text(samples[1]));
print(f32_text(tween.smoother(0.25)));
    print(f32_text(tween.ease_in(0.5)));
    print(f32_text(tween.ease_out(0.5)));
}
```

```text
0.25
0.84375
0.5
0.103515625
0.125
0.875
```

### `tween.repeat`

Wrap phase into the interval from zero up to one. At every integer the value returns to zero. Negative phases wrap in the same direction.

### `tween.ping_pong`

Alternate forward and backward trips. Even integers land at zero, odd integers at one. A round trip takes two phase units.

### `tween.smooth`

Ease in and out with a cubic curve. Speed reaches zero at each end. Input is limited to 0 through 1.

### `tween.smoother`

Ease in and out with a quintic curve. Speed and acceleration reach zero at both ends. Input is limited to 0 through 1.

### `tween.ease_in`

Start still and accelerate along a cubic curve. Input is limited to 0 through 1.

### `tween.ease_out`

Start quickly and slow to a stop along a cubic curve. Input is limited to 0 through 1.

## Choose an easing curve

Easing families differ in how sharply they start and stop. Sine curves are the gentlest, cubic and exponential curves are sharper, and circular curves end almost vertically. Back, bounce and elastic curves leave the range on purpose to suggest weight. Curves that use sines, powers or roots compute in `f64` and round once, so every target prints the same values.

```rustv playground
use std tween;
use std seq;

fn main() {
    print(f32_text(tween.ease_in_out(0.25)));
    print(f32_text(tween.sine_in(0.5)));
    print(f32_text(tween.sine_out(0.5)));
    print(f32_text(tween.circ_in(0.5)));
    print(f32_text(tween.bounce_in(0.5)));
    print(f32_text(tween.sine_in_out(0.5)));
    print(f32_text(tween.expo_in(0.5)));
    print(f32_text(tween.expo_out(0.5)));
    print(f32_text(tween.expo_in_out(0.25)));
    print(f32_text(tween.circ_out(0.5)));
    print(f32_text(tween.circ_in_out(0.25)));
    print(f32_text(tween.back_in_out(0.25)));
    print(f32_text(tween.elastic_in(0.5)));
    print(f32_text(tween.elastic_in_out(0.25)));
    print(f32_text(tween.elastic_out(0.5)));
    let wind_up = seq.map([0.0, 0.25, 0.5, 0.75, 1.0], tween.back_in);
    print(text_join([for y in wind_up { f32_text(y) }], " "));
}
```

```text
0.0625
0.2928932309150696
0.7071067690849304
0.1339745968580246
0.234375
0.5
0.03125
0.96875
0.015625
0.8660253882408142
0.0669872984290123
-0.08046874403953552
-0.015625
0.011969444341957569
1.015625
0.0 -0.0546875 -0.0625 0.2109375 1.0
```

### `tween.ease_in_out`

Accelerate along a cubic curve for the first half and slow down symmetrically in the second. Input is limited to 0 through 1.

### `tween.sine_in`

Start still and accelerate along a quarter of a cosine wave, more gently than `ease_in`. Input is limited to 0 through 1.

### `tween.sine_out`

Start quickly and slow to a stop along a quarter of a sine wave. Input is limited to 0 through 1.

### `tween.sine_in_out`

Ease in and out along half a cosine wave, the gentlest of the in-out curves. Input is limited to 0 through 1.

### `tween.expo_in`

Stay near zero, then rise sharply, doubling every tenth of the input. Zero maps exactly to zero. Input is limited to 0 through 1.

### `tween.expo_out`

Rise sharply and approach one, halving the remaining distance every tenth of the input. One maps exactly to one. Input is limited to 0 through 1.

### `tween.expo_in_out`

Accelerate and decelerate exponentially, with the halfway point at 0.5. Both endpoints map exactly. Input is limited to 0 through 1.

### `tween.circ_in`

Follow a quarter circle that starts flat and ends vertical. Input is limited to 0 through 1.

### `tween.circ_out`

Follow a quarter circle that starts vertical and ends flat. Input is limited to 0 through 1.

### `tween.circ_in_out`

Join circular acceleration and deceleration at the halfway point. Input is limited to 0 through 1.

### `tween.back_in_out`

Dip below zero, then pass the destination before settling. The curve is symmetric around `(0.5, 0.5)` and input is limited to 0 through 1.

### `tween.back_in`

Dip up to 8% below zero before accelerating to one. This mirrors `back_out`. Input is limited to 0 through 1.

### `tween.bounce_in`

Play `bounce_out` backwards, so the rebounds grow before the final rise. Input is limited to 0 through 1.

### `tween.elastic_out`

Overshoot one and settle like a released spring. The swing halves every tenth of the input and repeats every three tenths. Zero and one map exactly. Input is limited to 0 through 1.

### `tween.elastic_in`

Pull back like a spring before launching toward one. Zero and one map exactly. Input is limited to 0 through 1.

### `tween.elastic_in_out`

Combine spring-like acceleration and settling around the halfway point. Zero and one map exactly. Input is limited to 0 through 1.

## Choreograph a jump

Sample evenly spaced heights, or shape a cubic Bézier curve with two control values. Use separate calls for the x and y coordinates. Try a rebound for the landing or a small overshoot for a sign popping into view.

```rustv playground
use std tween;

fn main() {
    let height = tween.keyframes([0.0, 12.0, 0.0], 0.75);
    if let some(h) = height { print(f32_text(h)); }
    print(f32_text(tween.cubic(0.0, 8.0, 8.0, 0.0, 0.5)));
    if tween.back_out(0.75) > 1.0 { print("overshoot"); }
    if tween.bounce_out(0.5) < 1.0 { print("in the air"); }
}
```

```text
6.0
6.0
overshoot
in the air
```

### `tween.keyframes`

Interpolate linearly between neighboring entries in an evenly spaced list. Fractions outside 0 through 1 hold the nearest endpoint. One entry gives a constant. An empty list or nonfinite fraction returns `none()`.

### `tween.cubic`

Sample a cubic Bézier curve at a fraction limited to 0 through 1. The first and last values fix the endpoints. The middle two shape the path.

### `tween.back_out`

Pass a little beyond the destination before settling at one. The input is limited to 0 through 1. Feed the result into `lerp` to keep the overshoot.

### `tween.bounce_out`

Fall toward one and rebound three times with decreasing height. Input is limited to 0 through 1.

## Follow a moving target

Use a fixed maximum step for steady speed or a half-life to ease toward a target. A camera following a character can change its destination every update. Angles follow the shortest path through a full turn.

```rustv playground
use std math;
use std tween;

fn main() {
    let dt = 0.25;
    print(f32_text(tween.approach(0.0, 100.0, 80.0 * dt)));
    print(f32_text(tween.follow(0.0, 100.0, 0.25, dt)));
    let heading = tween.angle(math.radians(350.0), math.radians(10.0), 0.5);
    if math.cos(heading) > 0.999 { print("east"); }
}
```

```text
20.0
50.0
east
```

### `tween.approach`

Move by at most the supplied step, stopping at the target. A zero or negative step leaves the position unchanged.

### `tween.follow`

Halve the remaining distance once per half-life. Pass the interval since the previous update in the same units. A nonpositive interval holds the current value. For a positive interval, a nonpositive half-life snaps to the target.

### `tween.angle`

Interpolate radians along the shorter arc. An exact half turn goes in the positive direction. The fraction is limited to 0 through 1. The result stays near the starting angle, so it can be outside a single turn.
