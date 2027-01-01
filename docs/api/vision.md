# Prepare images and locate objects

`std vision` connects RGBA bytes, [tensors](tensor.md) and the coordinates of an original image. A model may expect a square input even when its source is wide. Keep the same `vision.Plan` with every prediction from that input. It records the rounded dimensions, padding and crop.

## Prepare a model input

The second pixel below has zero alpha. It takes the background color and contributes no green to the model. The plan adds one row above the image and one below it. For a loaded image `pic` use `image_width(pic)`, `image_height(pic)` and `image_bytes(pic)`.

```rustv playground
use std vision as v;
use std tensor;
use std encoding;

fn main() -> result<unit> {
    let pixels = hex"ff0000ff00ff0000";
    let p = v.plan(2,1,2,3,v.Fit::Contain)?;
    let batch = v.prepare(pixels,p,v.Channels::RGB,v.Filter::Bilinear,0x0000ff)?;
    let dims = tensor.shape(batch);
    print(f"{dims[0]} image, {dims[1]} rows, {dims[2]} columns, {dims[3]} channels");
    let mean = [0.5f64;3];
    let scale = [0.25f64;3];
    let model = v.normalize(batch,mean,scale)?;
    let preview = v.denormalize(model,mean,scale)?;
    let bytes = v.rgba(preview,0,v.Channels::RGB)?;
    print(encoding.hex(bytes[8..16]));
    ok(())
}
```

```text
1 image, 3 rows, 2 columns, 3 channels
ff0000ff0000ffff
```

### `vision.plan`

Supply source width and height, output columns and rows, and a fit. `Fit::Stretch` fills both axes independently. `Fit::Contain` keeps the whole image and pads the unused space. `Fit::Cover` fills the output and crops the excess. For proportional fits the second dimension rounds to the nearest pixel, with halves up and a minimum of one. An odd spare pixel goes on the right or bottom. Each side may span 1 through 65,536 pixels. Each grid may contain up to 16,777,216 pixels.

### `vision.prepare`

Pass four bytes per source pixel, ordered red, green, blue and alpha, in rows from the top with no extra stride. Supply straight alpha. The background is a 24-bit `0xRRGGBB` value for compositing and padding. The function blends in the supplied color space, then samples the result. `Channels::RGB` and `Channels::BGR` return three channels. `Channels::Gray` uses weights 0.299, 0.587 and 0.114 for red, green and blue.

Values range from zero through one in `[1,rows,columns,channels]` order. This is NHWC, the layout of [tensor.conv2d](tensor.md#filter-an-image). Join images with `tensor.concat(batches,0)`. Use `tensor.permute(batch,[0,3,1,2])` if a consumer expects channels first. The tensor limit of 16,777,216 values includes every channel. Large sources are sampled directly at the requested size.

### `vision.normalize`

For each channel, subtract its mean and divide by its standard deviation. Supply one finite mean and one positive finite deviation per channel, in model channel order. Use the same values that were used for training.

### `vision.denormalize`

Multiply by the standard deviation and add the mean. This reverses normalization up to floating-point rounding.

### `vision.rgba`

Select one image by its zero-based index in an NHWC batch. Choose the order used to prepare it. The output contains opaque RGBA bytes. Channel values outside zero through one are clamped. Values halfway between two bytes round up. To show the result, pass the column count, row count and these bytes to `image_rgba`.

## Enlarge F32 image bands

Use a flat channel-last list between the image codec and a model with single-precision filters. Split the low-resolution rows into adjacent intervals to bound output storage. Keep the entire input available so taps can read across interval boundaries.

```rustv playground
use std vision as v;

fn main() -> result<unit> {
    let rgb = v.rgb_f32(hex"000000ffffffffff","identity")?;
    let band = v.upsample_rgb_rows_f32(rgb,2,1,2,0,1,[])?;
    let rgba = v.rgba_f32(band,"identity")?;
    print(f"{rgba[0]} {rgba[4]} {rgba[8]} {rgba[12]}");
    ok(())
}
```

```text
0 64 191 255
```

### `vision.rgb_f32`

Unpack straight RGBA8 into normalized RGB triples. Ignore alpha. Supply `"identity"` to keep the stored transfer or `"srgb"` to convert sRGB into linear light. Use `"srgb-fast"` for models trained with a cubic approximation of that conversion. Each call requires at least one complete pixel and at most 16,777,216 output samples.

### `vision.upsample_rgb_rows_f32`

Pass a full RGB list, width, height, integer factor from 1 to 64, a half-open input row interval and an optional residual as a list. Pass `[]` for interpolation alone. The bilinear sampler places output pixels at half-pixel centers and extends the closest edge. An optional residual stores one RGB triple per subpixel, in `[end - first, width, factor, factor, 3]` order. The result has shape `[(end - first) * factor, width * factor, 3]`. An input can have up to 65,536 pixels on an edge and 67,108,864 pixels in total. Each nonempty band must fit 16,777,216 output samples. Nonfinite outputs return an error.

### `vision.rgba_f32`

Clamp finite RGB samples to the unit interval, apply the requested transfer, round to the nearest byte and append alpha 255. Use `"identity"` for an already encoded signal, `"srgb"` for encoding linear light as sRGB or `"srgb-fast"` for a square-root approximation paired with the cubic decoder. Supply complete triples and between 1 and 16,777,216 samples.

## Restore a mask

Extract a single score plane from a model output. Resize it to the model input size before mapping it back. A class ID mask needs nearest sampling. Probabilities can use interpolation.

```rustv playground
use std vision as v;
use std tensor as t;

fn main() -> result<unit> {
    let p = v.plan(4,2,4,4,v.Fit::Contain)?;
    let low = t.create([1,2,2,1],[1f64,0f64,0f64,1f64])?;
    let fine = v.resize(low,p.columns,p.rows,v.Filter::Nearest)?;
    let field = v.restore(v.plane(fine,0,0)?,p,v.Filter::Nearest,0f64)?;
    let separate = v.components(field,0.5f64,1,false)?;
    let linked = v.components(field,0.5f64,1,true)?;
    print(f"{list_len(separate)} regions across edges");
    print(f"{list_len(linked)} region across edges and corners");
    print(f"{linked[0].area} pixels");
    let opacity = v.alpha(hex"ff0000ff000000000000ffff",3,1)?;
    let sprites = v.segment(opacity,0.5f64,1,false)?;
    print(f"{list_len(sprites.regions)} sprites");
    ok(())
}
```

```text
2 regions across edges
1 region across edges and corners
4 pixels
2 sprites
```

### `vision.resize`

Resize an NHWC feature batch to the given columns and rows. The number of images and channels stays the same. The filter also applies to `prepare` and `restore`.

| Filter | How one output pixel samples the input |
| --- | --- |
| `Filter::Nearest` | Pick the closest pixel center. Ties go right or down. |
| `Filter::Bilinear` | Use [half-pixel centers](https://onnx.ai/onnx/operators/onnx__Resize.html) with edge values outside the grid, as in [bilinear interpolation](https://docs.pytorch.org/docs/stable/generated/torch.nn.functional.interpolate.html) with `align_corners=false` and no antialiasing. |
| `Filter::Area` | Average the exact covered fractions of the input pixels. Useful when shrinking an image or a probability field. |

### `vision.plane`

Select one zero-based image index and channel. The result has shape `[rows,columns]`. A single score channel can describe confidence in one object class or the intensity at every pixel.

### `vision.restore`

Resample a model-sized plane onto the original grid. Padding is discarded. Supply a finite fill value for areas lost in a cover crop. With area sampling, a partially visible pixel receives the corresponding fraction of the fill value.

### `vision.components`

Group scores at or above the threshold using edge neighbors. Set `diagonal` to true to include corners. The input must be a two-dimensional plane of probabilities from zero through one. Supply a positive minimum pixel count. Results follow the first pixel of each component in row order. Each contains its bounding edges, area in pixels, mean pixel center and peak score. At most 65,536 regions can be returned.

### `vision.alpha`

Supply tightly packed RGBA bytes and the source width and height. Each output value is the alpha byte divided by 255. Use `1f64/255f64` as a threshold to count every nontransparent pixel.

### `vision.segment`

Find the same regions as `vision.components` and return a label plane with the original shape. A label of zero means background or a region below the minimum area. Positive label `i` selects `regions[i-1]`. Use these labels to isolate sprites even when their rectangles overlap.

## Preserve transparent edges

The second pixel below hides blue under zero alpha. Interpolate red and blue in straight RGBA and the edge turns purple. Multiply RGB by alpha first and the middle pixel stays red at half opacity. Convert back just before encoding or drawing.

```rustv playground
use std vision as v;
use std encoding;

fn main() -> result<unit> {
    let pixels = hex"ff0000ff0000ff00";
    let x = v.premultiply(pixels,2,1)?;
    let y = v.resize(x,3,1,v.Filter::Bilinear)?;
    print(encoding.hex(v.straight_rgba(y,0)?));
    ok(())
}
```

```text
ff0000ffff00008000000000
```

### `vision.premultiply`

Decode one tightly packed RGBA8 image into `[1,height,width,4]`. The first three channels are the normalized color values times normalized alpha. The fourth channel is alpha. Up to 4,194,304 pixels fit. The input retains its color space.

### `vision.straight_rgba`

Convert one image from a four-channel premultiplied batch into tightly packed RGBA8. Alpha is clipped to zero through one. Clip the color channels to the alpha before dividing by it. Pixels whose alpha rounds to zero become transparent black. Use `vision.rgba` for ordinary RGB or gray model output.

## Process an image in tiles

Suppose each output pixel uses a 3 × 3 neighborhood. Each tile needs one pixel of context from the next tile. This example visits six single-pixel interiors. The two middle outputs see all six input values.

```rustv playground
use std vision as v;
use std tensor as t;

fn main() -> result<unit> {
    let x = t.create([1,2,3,1],[1f64,2f64,3f64,4f64,5f64,6f64])?;
    let weights = t.filled([3,3,1,1],1f64)?;
    let y = v.tiled(x,1,1,1,|patch| {
        t.conv2d(patch,weights,1,1)
    })?;
    let row = t.data(y);
    print(f"{row[0]} {row[1]} {row[2]}");
    ok(())
}
```

```text
12.0 21.0 16.0
```

### `vision.tiled`

`tiled(batch,side,margin,scale,apply)` traverses NHWC images in order and tiles from left to right, top to bottom. Each callback receives one image with an interior of at most `side` pixels on either axis plus up to `margin` input pixels on each edge. At image edges the patch stops at the true boundary. Return a batch of one with both patch dimensions multiplied by `scale`. Output channels may change from the input but must agree across all tiles. The operation discards the scaled margins and returns the first callback error immediately.

Use a margin of two for two successive 3 × 3 stride-one convolutions. A final [2× pixel shuffle](tensor.md#move-channels-into-pixels) needs `scale = 2` with the same margin. Operations that depend on a whole image, such as a global mean, can give different results in tiles. The full input and output remain resident. The smaller patches reduce the space needed for intermediate layers.

`side` and `scale` are between 1 and 65,536. The margin is at most `side` and can be zero. The call accepts up to 65,536 tiles across the batch. Each result axis is at most 65,536 pixels and the assembled output fits the tensor limit of 16,777,216 values.

## Select detections

Two predictions below describe the same object. Keep the stronger one and compare it with a labeled target. Both boxes and targets use pixel edges in `left, top, right, bottom` order. The first pixel spans zero through one with its center at 0.5. The right and bottom edges are exclusive.

```rustv playground
use std vision as v;
use std tensor as t;

fn main() -> result<unit> {
    let p = v.plan(4,2,8,8,v.Fit::Contain)?;
    let source = v.Bounds(1f64,0f64,3f64,2f64);
    let some(model) = v.project(p,source)? else { return err("cropped"); };
    if v.unproject(p,model)? != some(source) { return err("placement"); }
    let boxes = t.from_rows([[2f64,2f64,6f64,6f64],[2f64,2f64,5f64,6f64]])?;
    let scores = t.from_rows([[0.1f64,0.9f64],[0.2f64,0.8f64]])?;
    let candidates = v.detections(p,boxes,scores,0.5f64)?;
    let kept = v.nms(candidates,0.5f64,100,true)?;
    let expected = v.Detection(source,1,0.9f64);
    if kept != [expected] { return err("unexpected detection"); }
    let pairs = v.assign(kept,[v.Target(source,1)],0.5f64)?;
    if v.iou(kept[0].region,source)? != 1f64 { return err("wrong box"); }
    print(f"{list_len(candidates)} candidates, {list_len(kept)} kept");
    print(f"detection {pairs[0].detection} matches target {pairs[0].target}");
    ok(())
}
```

```text
2 candidates, 1 kept
detection 0 matches target 0
```

### `vision.Bounds`

Give the left, top, right and bottom pixel edges in that order. The right and bottom edges are exclusive. Fractional coordinates keep precision through resizing and cropping.

### `vision.Detection`

Pair a box with a zero-based class index and a probability from zero through one. Keep all boxes in a comparison in the same coordinate system.

### `vision.Target`

Label a reference box with a class index. Targets each match at most one detection, even when several predictions cover the same object.

### `vision.project`

Map source bounds into model coordinates, clipping to the visible region. A box entirely outside returns `none()`. Input bounds must have positive representable area and finite coordinates of magnitude at most 10¹².

### `vision.unproject`

Map model bounds back to the source with the actual horizontal and vertical scales. A prediction wholly in the padding returns `none()`. Clipped content cannot be recovered.

### `vision.iou`

Compute the intersection area divided by the union area of two valid rectangles. Two boxes sharing only an edge have zero overlap.

### `vision.detections`

Decode `[N,4]` boxes in model pixels and `[N,classes]` probabilities. Use [softmax](tensor.md#classify-a-batch) first for mutually exclusive logits. The highest score in each row wins, with the lower class index breaking ties. Keep scores at or above `minimum`, drop zero-area boxes and project visible predictions back to source coordinates. Reversed edges are invalid. There is no reserved background label.

### `vision.nms`

Apply [non-maximum suppression](https://docs.pytorch.org/vision/stable/generated/torchvision.ops.nms.html). Visit detections from highest to lowest score, retaining input order on ties. Drop a candidate when its overlap with a kept result is **greater** than the threshold. With `class_aware` set to true, compare only equal labels. Stop after `limit` results.

### `vision.assign`

For one image, visit detections in the same score order. Pair each with the unused target of the same label with the highest positive overlap at or above `minimum`. Earlier targets win ties. The returned indices address the input lists. Unpaired detections are false positives and unused targets are misses.

Scores and thresholds range from zero through one. Each list of detections or targets holds at most 65,536 entries. Suppression allows up to 33,554,432 candidate visits. Assignment checks this budget against the product of the input sizes. Raise the confidence threshold or limit the candidates before pairing a large set.
