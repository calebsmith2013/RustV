# Sample pixels and numeric signals

Use [raster.resize](raster.md#crop-and-scale-a-region) to resize a complete image. Use `resample` to read one channel, a tensor, or a grid with its own storage layout. The same [RustV implementation](../../core/resample.rv) runs in the playground and in a synchronous host.

## Enlarge a row

The two input pixels have values 0 and 12. Linear interpolation places the new pixel centers a quarter and three quarters of the way between them. Samples outside the row repeat its edge values.

```rustv playground
use std resample;

fn main() {
    let row = [0f64, 12f64];
    for x in 0..4 {
        if let some(v) = resample.sample(row, 4, x, resample.Filter::Linear) {
            print(f"{v:.1}");
        }
    }
}
```

```text
0.0
3.0
9.0
12.0
```

Change `Linear` to `Nearest` for a sharp edge, or try `Cubic` and `Lanczos3` on a longer signal. Cubic and Lanczos filters can overshoot. Clamp at the end when converting back to bytes.

### `resample.sample`

Return a normalized, double-precision value at output index `index`. Empty input, oversized dimensions, an out-of-bounds index or zero total weight returns `none()`. The signal stays available to the caller.

## Reuse an axis across channels

Use a window to find the input pixels that contribute to one output position. The first two samples in this example both come from pixel zero. Each has a different weight.

```rustv playground
use std resample;

fn main() {
    let filter = resample.Filter::Linear;
    let some(span) = resample.window(4, 8, 0, filter) else { return; };
    let expected = resample.Window(4, 2, -0.25f64, -1f64, 1f64, filter);
    if span != expected || resample.tap(span, 0) != some(resample.Tap(0, 0.25f64)) { return; }
    for i in 0..span.count {
        if let some(item) = resample.tap(span, i) {
            print(f"pixel {item.index}, weight {item.weight:.2}");
        }
    }
    print(f"{resample.kernel(resample.Filter::Cubic, 0.5f64):.4}");
}
```

```text
pixel 0, weight 0.25
pixel 0, weight 0.75
0.5625
```

To sample a color image, prepare one window per output column and row. Multiply each horizontal weight by each vertical weight. Read the pixel at those two indices, add its weighted channels, then divide each sum by the sum of the products. For translucent colors, multiply RGB by alpha before filtering and unpremultiply after filtering if the output uses straight alpha.

### `resample.window`

Find the sampling interval for an output index. Both dimensions must be in `1..=4294967295` and the index must be less than the output length. Invalid arguments return `none()`. Each input pixel center has an integer coordinate. When shrinking, the linear, cubic and Lanczos filters widen to include more input pixels. Nearest always uses one pixel and chooses the larger index for a tie.

### `resample.tap`

Return one input index and its raw weight, or `none()` if the offset is outside the window. Iterate from zero to `span.count` exclusive. Distance is measured before clamping the input index. The weights can be negative and their sum can differ from one.

### `resample.kernel`

Evaluate the filter at a signed distance in pixels. Nearest has support from −0.5 inclusive to 0.5 exclusive. Linear uses a triangle of radius one, cubic uses Catmull–Rom with radius two, and Lanczos uses a sinc window of radius three. Non-finite distances return zero.

### `resample.Window`

Construct a window from the input extent, tap count, center, first sample position, distance scale and filter. Prefer `resample.window` when computing coordinates from image dimensions.

### `resample.Tap`

Pair an input index with a weight for use in a custom sampling table. The first pixel is `resample.Tap(0, 1f64)` with unit weight.
