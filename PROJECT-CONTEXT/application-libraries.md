# Application libraries

Keep public implementations and tests in RustV. The [library guide](library.md#add-or-extend-an-api) lists the compiler, target and guide registrations. For a pure module, the native and web bindings only include the generated translation and its type aliases. Embedded hosts compile the same source. A playground helper must also be in `tools/build_docs.py`. Its imports must work in the interpreter.

## Tensors and dense networks

`core/tensor/tensor.rv` validates shape and finiteness before exposing an opaque tensor. Row-major projection uses zero strides for singleton axes so broadcasting does not allocate two expanded operands. The 32-axis and 16,777,216-element limits also apply to computed shapes. Attention stores one score row and omits future positions before computing any dots. Image filters use NHWC inputs and HWIO kernels.

The F32 row kernels in `core/tensor/tensor_spatial.rv` share immutable prepared images and filter banks. The prepared dimensions count output positions. Use a border of zero for complete windows, one to preserve the shape and two to propagate a valid filter’s derivative back to every input. Keep the matrix window offsets identical for both constructors. Check `test_tensor_f32_valid` against the F64 convolution, the unfolded matrix product and the full adjoint. Guard columns allow four samples at a time even for a partial group at the end of a row. Keep the 16,777,216 element limit on padded storage and on each output range. Compare each input layout, uneven output blocks and joined ranges with the F64 convolution in `stdlib.tensor`. Check the backward pass using the adjoint identity for independent input, filter and bias variations.

For F32 inference, avoid one shared-list update per output sample in the convolution loop. Fill a 128-value array before appending. Ask for the capacity once outside the loop because the array argument is passed by value. A single-column result uses one accumulator per output lane with the same six-column source pitch in both padding modes. For 16 or more rows, accumulate means in groups of 128 channels with each sum in row order. Keep the original scale multiplication inside the sum. Channel splines apply a single widened triple to up to 64 consecutive rows without allocating a slope cache. Check short stripes, signed zero and exact agreement with single-row splines in `test_tensor_f32_row_boundaries` using `python3 tools/contracts.py stdlib.tensor --stage 2 --cases 256 --sdk-coverage --timeout 1800`.

For a separate matrix engine such as the [compute package](compute.md), `kernel3x3_matrix_f32` and `unfold3x3_rows_f32` share one ordering across banks. Check the integer-valued equivalence test on both sides of row and channel block boundaries. Restrict the interval before unfolding because each input contributes nine columns per channel. Keep the optional package out of standard builds.

The F32 vision bridge converts straight RGBA8 and normalized RGB samples without allocating F64 intermediates. Write opaque RGBA8 into one prefilled buffer. The synchronous `bilinear-srgb-fast` path in `core/raster/raster_resize.rv` computes the same opaque enlargement without storing float images. Borrow the 256-entry transfer table through a scratch F32 view to avoid copying an indexed array for every tap. Keep its transfer, tap phases and evaluation order aligned with `core/vision/vision.rv`. Both paths discard the fraction of a clipped, scaled channel directly from the binary32 significand. Check all integer zoom factors against the unfused transfer in the raster contract tests. Compare the bytes for factors 1 through 8 in `test_raster_resampling` with `python3 tools/contracts.py stdlib.raster --stage 2 --cases 256`. Keep the transfer and byte conversion inside the inner loop to avoid allocating a boxed helper per channel. Check finiteness before clipping. The significand shift in `rgba_f32` only applies to scaled samples in [1,255). Compare the adjacent binary32 values on both sides of all 255 rounding boundaries in `test_vision_f32_pixels`. Keep `srgb-fast` explicit for models trained with the approximate transfer. The default choice for an already encoded signal is `identity`. Enlarge intervals against the full source, using top and bottom taps outside the current interval, and index the residual relative to its first low-resolution row. In the tensor module the spline's scale applies before the nonlinearity and appears in the input derivative. Use `_spline_weights` for the integrated basis and its slope gradients. Evaluate the scaled input and accumulate contributions in F64 before narrowing the results. `tests/contracts/stdlib/tensor.rv` covers cancellation at the knots, within the cubic and across samples. Mean reduction follows the original sample order to avoid tile-dependent rounding. Run the vision and tensor contracts, the source attribution check and the playground examples when changing these paths.

`core/neural/neural.rv` uses the same matrix products for prediction and derivatives. A hidden layer applies its activation after bias. Leave the last layer linear so cross entropy can use log-softmax directly. The parameter order is input by output followed by biases, in layer order. `RVN1` and `RVA1` use distinct headers so an inference-only save cannot silently reset Adam. See the [wire format](../docs/api/neural.md#resume-a-shuffled-epoch) before changing either. The scaler and data order belong to the application.

Grouped ranking uses one score per candidate and a local target index per group. Check group lengths against the remaining rows before accumulation. Only the output derivative changes. Reuse the ordinary backpropagation, clipping and Adam state so models and checkpoints stay interchangeable. Keep the uneven-group, numerical derivative and singleton cases in `tests/contracts/stdlib/neural.rv`.

Run `make compiler build/rustv2`, `python3 tools/contracts.py stdlib.tensor stdlib.neural` and `build/rustv1 run examples/shape_classifier.rv -- build/marks.rvn`. The contracts include numerical derivatives, a resumed short batch, truncated files, index extremes and an independent batched product. The classifier uses held-out noise on the same set of stroke positions. Use `python3 tests/stages/module_targets.py` and `make docs && node tests/browser/docs_api.cjs` for embedded and playground coverage.

### Tensor views and sparse aggregation

[Views](../core/tensor/tensor_views.rv) keep the original tensor and its copy-on-write lists. Store the lowest physical offset plus unsigned strides and direction bits. A broadcast stride is zero. Single-item slices have stride zero even for a step of `~0`. Walk last-axis runs during materialization and backward scatter to keep per-element futures and cloned shape lists out of the hot loop. Measure input, view and export separately with [the memory example](../tools/kernels/README.md).

[Sparse matrices](../core/tensor/tensor_sparse.rv) sort by coordinate and original position before summing. Return weight derivatives in canonical nonzero order. Both reverse paths accumulate into the original feature layout, including repeated positions. Budget the sum of all returned f64 payloads. Check the sparse work limit separately because the result can be small even when many edges contribute. These are explicit backward operations, independent of the autodiff graph.

Keep the compressed coordinates separate from trainable weights. A zero in a replacement vector still has a derivative and an Adam slot. Never canonicalize the pattern again during a step. [Autodiff](../core/tensor/autodiff_ops.rv) reconstructs one view from its recorded input for each direction. A fixed sparse matrix uses a transposed product during backpropagation. Computing and discarding the weight slope here could overflow on an otherwise valid feature derivative.

Run `python3 tools/contracts.py stdlib.tensor_views stdlib.tensor_sparse stdlib.autodiff_sparse --stage 2 --cases 512`. Compare the playable examples in [the tensor guide](../docs/api/tensor.md) with the same source on the native SDK.

### Local vector search

[The index](../core/tensor/tensor_vectors.rv) stores raw rows and unit
directions. Scale by the largest absolute component before squaring so
subnormals and the largest finite values keep their direction. Filter
before the bounded heap. Keep the weakest candidate at its root and use
the full collection and ID as the tie break. The index permits 65,536
features, 65,536 keys and at most 16,777,216 stored components before
normalization. A query visits every row.

[SafeTensors](../core/safetensors/safetensors.rv) stores the original
matrix plus a length-prefixed key table in the same sorted order. Check
the dimensions before reading rows, including height zero. The version
tag describes the file layout. Applications track their own model version.
Run `python3 tools/contracts.py stdlib.tensor_vectors --stage 2 --cases 256 --sdk-coverage --timeout 1800`
and [export and query in separate processes](../docs/text-models.md#search-a-local-guide).

## Sprite editor

[Cutline](../docs/web-forms.md#pack-sprites-in-cutline) builds the export
set before comparing the form revision and publishing it to a single
`task.Slot`. Keep the version in the form action and asset URLs. A stale
tab cannot replace a newer project or fetch an export from another sheet.
Run `build/rustv1 test examples/web/cutline.rv` for source round trips,
bad input, Host and Origin checks and stale form revisions. The starter
art is part of the source. Its RVAT export is also the game fixture.

## Vision

`core/vision/vision.rv` accepts tightly packed RGBA bytes so model input, feature resizing, mask processing and box association can also run in synchronous imports. The public [vision guide](../docs/api/vision.md) uses NHWC like `tensor.conv2d`. Keep integer resize placement with each frame. Recomputing a single ideal scale loses the rounding on the second dimension. An area filter shrinks the smaller output axis first when the other axis grows. Clip inverse taps to the visible crop before iterating to avoid expanding a long thin image into a giant square.

Run `python3 tools/contracts.py stdlib.vision stdlib.tensor --stage 2 --cases 256`. [Vision tests](../tests/contracts/stdlib/vision.rv) cover area conservation, byte-level compositing, half-pixel centers, extreme aspect ratios, NMS ordering, target reuse, and region connectivity. Numeric spot checks used [PyTorch bilinear](https://docs.pytorch.org/docs/stable/generated/torch.nn.functional.interpolate.html) with corner alignment and antialiasing disabled, separate overlap weights for area sampling and SciPy region labeling. Those external checks are supplementary.

`vision.tiled` grows each patch into the surrounding image, then copies only the scaled interior. This keeps the same padding boundary for convolution and pixel shuffle. The callback may change depth. Contract tests compare two-image batches with a whole-image run and check asymmetric last tiles, rejected counts, propagated errors and all 256 byte alpha values. Premultiplied RGB prevents hidden colors from leaking into interpolated edges.

## Sprite enlargement

[Loupe](../docs/learning.md#enlarge-a-sprite-with-loupe) uses two stride-one 3 × 3 layers, so `examples/ai/loupe.rv` asks `vision.tiled` for a two-pixel margin. Keep the per-plane range limiter inside the tile callback and restore each atlas frame before inference. The area constraint holds for the unbounded prediction. The F32 model was generated entirely by `learn_loupe.rv`. Training seeds are 184–4023, validation begins at 40241 and the test batch at 71761.

Run the training command in the guide followed by `cmp build/learned.safetensors examples/ai/loupe.safetensors` on the Linux SDK. Use the tests in `examples/ai/loupe_test.rv` for the held-out error, area round trip, tile independence and a sheet containing two touching sprites and an empty frame. Keep the portable asset list in `tools/build_portable_sdk.py` aligned with the glob in `mk/library.mk`.

## Sprite sheets

`core/atlas/atlas.rv` uses `vision.segment` to isolate alpha-connected sprites even when boxes overlap. Packing preserves frame order and untrimmed origins for animation and hit testing. The skyline search is deterministic and bounded, without rotation or a fit guarantee. [RVAT v1](../docs/api/atlas.md#atlasdirectory) stores the same directory before raw pixels or beside a separate PNG. Imported frames may alias texels. Limits apply independently to output and total original area so repeated references cannot expand without bound.

Run `python3 tools/contracts.py stdlib.atlas stdlib.vision --stage 2 --cases 256` for generated trimmed round trips, placement, label and malformed input checks. See the [Lantern example](../docs/lantern.md#draw-a-trimmed-frame) for display coordinates.

## Differentiable graphs and weight exchange

`core/autodiff/autodiff.rv` records only a requested target’s dependencies. `core/tensor/autodiff_ops.rv` implements the reverse rules and is included in the same module. Keep the parts below the browser source size limit. A shared input gets contributions from every path. Inverted dropout replays its mask, and attention recomputes each score row. Adam compares parameter values with the trace and clips the joint gradient before updating either moment.

`core/safetensors/safetensors.rv` parses the restricted JSON directory directly to detect duplicate names before any map can overwrite one. Validate byte ranges independently of member order. Raw inspection permits empty entries and nonfinite bit patterns. Converting to a tensor enforces dense, finite values. Round binary64 directly to the two 16-bit formats to preserve ties around a binary32 rounding boundary.

Run `python3 tools/contracts.py stdlib.autodiff stdlib.safetensors` for central differences, masked attention, deterministic replay, optimizer restart, malformed files and conversion edges. [Ink Lab](../docs/learning.md) uses the same RustV graph for training and interactive inference. Regenerate the original `examples/ai/ink.safetensors` with the guide’s trainer and verify the two `ink_test.rv` cases. Its JSON replay exercises the sample buttons, drawing and undo.

## Spatial layers

`core/tensor/tensor_spatial.rv` maps depthwise HWCM weights to grouped
HWIO without rearranging elements. Restore HWCM on the way back in
`core/tensor/autodiff_ops.rv`. Both grid passes use `_grid_point`. A tap
at `size(x)` means zero padding and must never index an image. The
alignment flag affects both grid generation and sampling. Singleton
axes need their own derivative checks. Use `python3 tools/contracts.py
stdlib.image_models --stage 2 --cases 256` for independent triangle
weights, central differences on a mask and affine map, repeated samples, singleton
axes and failed shape checks. Run `build/rustv2 run examples/ai/align_chart.rv`
to recover a rotated, scaled and translated chart in four updates.

`core/tensor/tensor_spatial.rv` uses the same HWIO weights for both directions.
The input-channel axis is local to one group. The output axis spans all
groups. The forward and transposed maps share the loop over valid taps.
Keep `_tap_range` in `core/tensor/autodiff_ops.rv` in sync with `_taps`. Clipping
before iteration bounds work even with a large virtual border. Each
extent check precedes multiplication. A stride or dilation of `~0` can
be valid when the corresponding step count is zero.

Run `python3 tools/contracts.py stdlib.spatial stdlib.tensor stdlib.autodiff --stage 2 --cases 256 --timeout 720`.
The tests include adjoint identities, generated shapes, empty tap ranges,
a depthwise multiplier, and finite differences through a shared encoder
and decoder. Additional comparison used double precision
[Conv2d](https://docs.pytorch.org/docs/stable/generated/torch.nn.Conv2d.html),
[ConvTranspose2d](https://docs.pytorch.org/docs/stable/generated/torch.nn.ConvTranspose2d.html)
and [PixelShuffle](https://docs.pytorch.org/docs/stable/generated/torch.nn.PixelShuffle.html).
Convert NHWC to NCHW and HWIO to OIHW. For asymmetric padding, pad before
the forward operation and crop after its transpose. The output adjustment
uses the [per-axis equation](https://onnx.ai/onnx/operators/onnx__ConvTranspose.html).
These checks need no external packages in the RustV suite.

Run `python3 tests/stages/module_targets.py` to check synchronous imports. Its
independent `PARTS` table must match the files included by `compile_imports`
in `bootstrap/synchronous.rs`. Keep `json_literal` under both `webapp` and
`safetensors`. A missing companion stops the test before individual and
combined module emission. Compiled web also includes the public module from
`stdlib/modules/json/adapter.rv`, shared with the native SDK.

## Recurrent layers

`core/tensor/autodiff_recurrent.rv` uses one scan, then separate views of
the sequence and final states. Preserve the gate order and reset placement
documented in `docs/api/autodiff.md` so weights can be loaded without a
transpose. The last slot stores the carry, even for a row of length zero.
Reverse within the valid prefix and write outputs back in original order.
Recompute gates from the trajectory during backpropagation to avoid a
graph proportional to sequence length. Skip the discrete length edge in
`core/autodiff/autodiff.rv` for the same reason as embedding IDs.

Run `python3 tools/contracts.py stdlib.recurrent stdlib.autodiff --stage 2 --cases 256`.
`tests/contracts/stdlib/recurrent.rv` checks all operands by central
differences, shared weights, both traversal orders, exact continuation
and zero-length rows. For an independent comparison, use double precision
GRU and LSTM layers with one direction, batch first, no projection and
bias enabled. Evaluate each valid prefix separately and reverse its input
and output for a reverse scan. A zero-length row bypasses the layer.

## Gesture reader

[Windpost](../docs/learning.md#recognize-a-drawn-gesture) shares preprocessing
and the model between training and play in `examples/ai/ribbons.rv`.
The mask excludes padded points from the final GRU state. The generator
varies the sampling rate, but direction comes from the order of points.
Changing features, gate order or label order requires a new model identifier,
weights and validation examples. The sample set is synthetic.

Keep `ribbons.safetensors` and `windpost.json` beside the source in the SDK.
The first test in `ribbons_test.rv` uses paths independent of the generator.
Run `build/rustv1 test examples/ai/{ribbons,ribbon_samples,ribbons_test}.rv`
and `build/lantern-local/rustv1 test examples/ai/{ribbons,ribbon_samples,windpost}.rv`.
The latter also verifies all eight gestures in the replay. See the guide for
training, the held-out check and compiled web export.

## Tokenization and indexed losses

`core/tokenizer/tokenizer.rv` orders candidate pairs by rule ID and byte offset. Existing entries in the heap can become stale after another merge. Check both current neighbors before applying a candidate. Raw ID files from [the converter](../examples/ai/tokens.rv) carry no vocabulary ID, so keep them with the exact vocabulary. The stream decoder validates incomplete UTF-8 prefixes before saving them.

`core/tensor/tensor.rv` stores exact indices in ordinary dense tensors. The top-k heap keeps the weakest selected class at its root and resolves equal scores by lower index. In `core/autodiff/autodiff.rv` and `core/tensor/autodiff_ops.rv`, embedding and sparse loss skip their discrete input edge during backpropagation. Passing a zero into a singular derivative would still allow a spurious failure. Run `python3 tools/contracts.py stdlib.tokenizer stdlib.tensor stdlib.autodiff --stage 2 --cases 256` to compare with sequential rule application, independent rankings, a dense loss and numerical derivatives.

Run `python3 tests/sdk/docs.py` after `make compiler-lantern docs` to compare the `token-batch` example in `docs/text-models.md` with the playground and the native driver. Its two rows of three token IDs each produce four features per input position.

## Causal decoder

`core/transformer/transformer.rv` has two paths. The graph scores selected positions for prediction and backpropagation. A cache computes only the new query, appending immutable key and value tensors along the time axis. Appending copies prior rows. Keep attention scaling, normalization epsilon and head ordering identical. `python3 tools/contracts.py stdlib.transformer --stage 2 --cases 256` compares prefixes, derivatives, chunked sampling and archive validation.

The affine path in `core/tensor/tensor_quantized.rv` uses one F32 scale
and one signed zero point for an entire list. Preserve all 256 codes
and round halfway cases away from zero. `test_tensor_affine_i8_rounding`
compares the bit calculation with `math.round` on both sides of ties.
For matrix products, bind the byte to a local before indexing the
256-entry lookup table. This avoids copying the array in the inner loop.
The stage-two command below covers both weight layouts.

`core/tensor/tensor_quantized.rv` stores signed levels in row order with
symmetric limits, F32 scales and low nibbles first. Start each row at
a new byte even for odd widths. The compact path in `core/transformer/transformer.rv`
transposes projections so each dot product reads one contiguous row.
Read lookup tables in their original order. Share cache and sampling
logic with dense models and keep accumulation in feature order for
exact agreement with expanded weights. Compare directory checks with
payload validation separately. Run
`python3 tools/contracts.py stdlib.tensor_quantized stdlib.transformer --stage 2 --cases 256`.
[Checkpoint measurements](../docs/text-models.md#compare-weight-formats)
use `examples/ai/compact_flags.rv`. Recheck them when changing the fixture
or storage format.

[Flagwatch](../docs/text-models.md#train-and-check-flagwatch) uses a fixed split by assignment before generating prompt variants. Rebuild the fixture with the documented trainer. The bundled F32 file has two known held-out misses. If intentionally retraining, check `examples/ai/flags_test.rv`, the M shortcut and score in `examples/ai/flag_lab.rv`, the guide and the screenshot together. Re-run `examples/ai/flag_lab.json` in Lantern after changes.

### Paged decoding

`core/transformer/transformer_batch.rv` shares the single-token projection
path with `Cache`. Pool ownership counts belong to one immutable batch state.
Full pages can stay shared. A partial tail needs one fewer copy when all
owners advance in one round. Check this before advancing any sequence.
Sample at the individual sequence position to preserve seeded output across
reordering and cancellation. Slots can be reused but IDs never repeat along
a state history. The CPU implementation evaluates the requests in order.
`core/tensor/tensor_attention.rv` normalizes across the visible prefix of
all pages so boundaries cannot change the result.

Run `rustv run examples/ai/dispatch.rv` and
`python3 tools/contracts.py stdlib.paged_decoder stdlib.transformer stdlib.tensor --stage 2 --cases 256`.
The comparisons use full attention, independent dense caches and packed caches.

### Low-rank adapters

`core/autodiff/autodiff_lora.rv` rewrites every right-hand product of a
named matrix, including tied weights. Retain graph indices for dropout.
The reverse pass in `core/autodiff/autodiff.rv` stops at the base but
propagates dX. `minimize` marks descendants of optimizer inputs before
reversing. Omitting the unused side of a matrix gradient also avoids a
nonfinite derivative on a frozen parameter poisoning the update.
See `core/tensor/autodiff_ops.rv` and `tests/contracts/stdlib/lora.rv`.

`core/transformer/transformer_lora.rv` separates floating-point deltas
(`rustv-lora-v1`) from F64 Adam state (`rustv-lora-adam-v1`). Use a stable
base identifier because identical decoder shapes can have unrelated
weights. `examples/ai/tune_flags.rv` derives it from the base file and
resumes at step 24. Run the [example](../docs/text-models.md#change-the-answer-rule)
and `python3 tools/contracts.py stdlib.lora stdlib.autodiff stdlib.transformer
--stage 2 --cases 256`. Test Lab checks include central differences and
inconsistent SafeTensors directories.

## Weighted navigation

`core/navigation/navigation.rv` indexes a heap by cell so a better route can move an existing entry up. A* and multi-goal fields search backwards. Charge the cost of the cell the actor enters on the forward journey. The forward budget search charges its neighbor instead. Sight lines compare rational crossing times and test both side cells at a corner. Clearance is a horizontal and vertical pass over the wall mask, including the exterior.

Run `python3 tools/contracts.py stdlib.navigation` to compare both searches to repeated forward relaxation on generated boards. With the [Lantern SDK](lantern.md), run `build/lantern-local/rustv1 test examples/lantern/night_ferry.rv`. Set `RUSTV_LANTERN_REPLAY=examples/lantern/night_ferry.json` and `RUSTV_LANTERN_PREVIEW_FILE=build/voyage.png` when running the example with a fresh preview path. The replay should print `Harbor lit` with 48 fuel left. Cache the closest route between voyages and the pointer route while a tile stays selected. Re-running both searches on every idle frame can dominate the interpreted replay.

## Forms and layout

`core/forms/forms.rv` keeps the schema, saved values, draft values and interaction state separate. Field-level errors are visible on touch or submission. Built-in errors take priority over application rules. A change to any value invalidates custom errors because a rule can span fields. Binding a submission rejects repeated, disabled and unknown keys before exporting pairs. Do not let a missing key re-use the initial value. A missing checkbox is unchecked.

`core/layout/layout.rv` uses half-open rectangles and checked extents. Track allocation removes saturated tracks before rounding cumulative proportional shares. This gives the last flexible track any remaining pixel without exceeding its cap. Virtual scrolling clips first and last rows without allocating the full list.

Run `python3 tools/contracts.py stdlib.forms stdlib.layout` for malformed submissions, dates, whole-number extremes, 400 generated track sets and per-pixel scroll hits. Run `make docs && node tests/browser/docs_api.cjs` to exercise the same guides in the playground. For character scans in interpreted helpers use `text.codepoints`. The worker lacks the core byte-at-offset call.

`core/forms/forms_review.rv` keeps review tickets local to a single
editor. Recheck on every edit, including invalid or identical values, to
invalidate an older request. Pass replies to the latest snapshot. The
contract in `tests/contracts/stdlib/forms_review.rv` covers out-of-order
replies and simultaneous schema, cross-field and server errors.
`forms.local_issue` deliberately ignores visibility and application
messages. HTML checks local validity before choosing an input type so a
bad draft survives a browser round trip while a valid date still gets
a picker. Run `python3 tools/contracts.py stdlib.html stdlib.forms_review`.

### Portable form designs

`core/forms/forms_design.rv` keeps one validated, untouched `Form` and the
ordered list of rules. Imported designs pass the same checks as new ones.
Use `source.quote` and `source.unquote` for the string columns. The synchronous
compiler embeds `source` and `forms` but cannot import the whole JSON module.
The header includes both counts so a truncated design cannot silently lose
a validation rule. The format excludes interactive drafts. Layouts with
breaks use version two with a trailing header count and a counted tail of
`page` rows. A single page preserves version one byte for byte. Keep
`core/forms/forms_pages.rv` in the generated library, synchronous compiler
and documentation source lists. Both desktop and web use `advance_page`.
The final submit must recheck the full schema and relations because all
hidden values posted by a browser are editable.

`ui.design_panel` installs the rules in the panel itself. Both Enter and
pointer release use `_activate` in `core/ui/ui.rv`. A model replacement
checks that the rule endpoints are still valid. `ui.form_view` in
`core/ui/ui_view.rv` reserves `@fields` for the scrolling pane and
`@submit`, `@reset`, `@next` and `@back` for actions. The field name
grammar excludes `@`. Rebuild the pane after a page change to reset
capture and reveal the focus. Run
`python3 tools/contracts.py --stage 2 stdlib.forms_design stdlib.forms_pages stdlib.ui_input`.

### Display scale and form state

`core/ui/ui_display.rv` maps the screen rectangle to one zero-origin
logical grid. For each axis the pointer maps by flooring its position
times the logical size divided by the screen size. Round both edges of
a logical box up on the way back. Use the two actual sizes in both
directions because an integer percentage can leave a partial pixel.

`View` keeps the original design only for automatically laid out forms.
On resize preserve the current page, draft and focus. Drop stale actions
and pointer capture. Below 240 by 168 logical pixels the same `@fields`
pane owns the buttons. This makes all actions reachable at 200% without
shrinking their hit areas. The motion flag affects decorative timing only.

Build a fresh form on each generated display in `test_ui_display_reflow`
and `test_ui_display_pages`. Check the layout of an untouched resized
form against a fresh one before exercising edited state. Constructing
only the fixed examples left `ui.display_form` outside input trials.

Run `python3 tools/contracts.py stdlib.ui_input --stage 2` for boundary,
selection and page changes. `make check-lantern-standalone` exercises
`tests/programs/lantern/lantern.rv` against the engine. Its display
samples check the logical hit against the drawn pixel at 100%, 137% and
200%, including a screen with a nonzero origin. Run
`build/lantern-standalone/rustv test examples/lantern/night_pass.rv`
for the preference changes in the [ticket example](../docs/lantern.md#change-display-settings-during-an-edit).
The browser check in `tests/browser/web_target.cjs` runs the recorded
`examples/lantern/night_pass.json` events against the generated application.
Keep the focus, contrast, scale and ticket assertions in sync with both
the native preview and the example when changing this flow.

### Recoverable form history

`core/forms/forms_draft.rv` keeps a bounded list of normalized edits.
For each affected field the file records its original saved value and
the value immediately before its oldest retained edit. These can differ
after eviction. Restore maps by name and kind and uses the latest clean
form for untouched controls. Compare both the saved and current values
before applying decisions. A successful merge still needs validation and
a conditional write. Never persist prior approvals or reviewed choices.

Check `python3 tools/contracts.py stdlib.forms_draft --stage 2 --cases 128`.
`tests/sdk/lantern_build.py` runs `tests/programs/lantern/print_studio_save.rv`
against a temporary store. Print Studio uses a separate recovery slot
and a compare-and-replace blank marker to avoid clearing a newer draft.

## Image editors and split panes

`core/ui/ui_canvas.rv` maps half-open edges up and pointer positions down. The 2²⁰ bounds keep products during anchored zoom in range. A divider keeps its last requested fraction through temporary layout constraints. Run `python3 tools/contracts.py --stage 2 --cases 256 stdlib.ui_canvas` to check inverse mappings, edge coordinates and capture rollback.

`native/lantern/canvas.rv` caches no global state. `examples/ai/loupe_view.rv` keeps one predicted image per current edit and two visible sprites per projection. Compare the clipped draw to SDL region blending in `tests/programs/lantern/lantern_canvas.rv` because the centered sprite path rounds intermediate color channels differently. Run `build/lantern-local/rustv1 test examples/ai/loupe.rv examples/ai/loupe_view.rv` and use the [recorded edit](../docs/learning.md#edit-a-sprite-in-loupe-studio) for native and browser checks.

The browser player limits each callback. The editor advances one 12 × 9 input tile per frame. Each tile includes two extra pixels of context where available for the two 3 × 3 filters. Preserve the halo in both invalidation and inference. The program test checks every output byte against a full prediction before and after an edit at a tile corner. Replay `examples/ai/loupe_view.json` through frame 60 to include the PNG export.

## Interactive panels

`core/ui/ui.rv` is a value-based state machine. Store keyboard focus and pointer capture separately. A button requires both edges over the same control. Disabled controls block hits and skip traversal. A change of model or geometry preserves focus by name and cancels capture. Text offsets are scalar indices. Multiplication for stepped sliders uses `math.mul_div` and the low word of the exact remainder to round even at the full unsigned range.

`native/lantern/panel.rv` shares geometry between drawing and hit testing. It uses the comfortable bitmap face at seven logical pixels per scalar, an 18-pixel line, a nine-pixel horizontal inset and nine-pixel endpoint padding for slider thumbs. Mouse clicks use release coordinates. Immediate actions live for one step. Pass changed models back through `ui.replace`. Windowed and browser inputs are normalized before calling `ui.step`.

Run `python3 tools/contracts.py stdlib.ui --stage 2 --seed 637468 --cases 256 --sdk-coverage`.
The [panel tests](../tests/contracts/stdlib/ui.rv) check full-width slider
ratios by carrying the integer remainder through at most 64 additions.
Exercise a single-pixel track separately from normal pointer rounding.
The nested pane tests check how wheel movement passes to a parent and
whether a scrollbar thumb returns to the original offset after rounding.
Desktop input trials cover focus restoration and typed menu selection
at 699, 700 and 701 ms, near the largest tick and after a clock rewind.
Replay `0` to check the dialog and command limits in `core/ui/ui_overlay.rv`.

Build the [Lantern SDK](lantern.md), test `examples/lantern/print_studio.rv`, then run it with `RUSTV_LANTERN_REPLAY=examples/lantern/print_studio.json` and a fresh `RUSTV_LANTERN_PREVIEW_FILE`. Expect `Saved Morning ferry / 12 prints` in isolated storage. Use the [web export](../docs/lantern.md#build-a-form-with-a-live-preview) to check the same recording. Rebuild the frontend before regenerating capabilities when a new helper imports a new standard module.

In `core/ui/ui_input.rv`, `panel_preedit` and `view_preedit` keep the
candidate and the original line in the panel. Keep the complete form
out of that private record. Restore a token only when the field, draft
and selection match. `lines` renders the candidate. `selection` keeps
returning the original draft. A conversion and Return often arrive
together, so `_keyboard` commits before checking for the default button.
Resize retains a preview. Retire it on blur, pointer selection or
cancellation. See `test_ui_preedit_delivery` in
`tests/contracts/stdlib/ui_input.rv`. The accessible control list includes current draft
values, so keep it inside the bridge. Platform event and screen-reader
bindings are separate work. The manual shows how to record one commit
in `history`. Recheck with `python3 tools/contracts.py stdlib.ui_input stdlib.forms_review --stage 2`.

## Nested scroll panes

`core/ui/ui_view.rv` shares the panel's pointer and keyboard transitions in `core/ui/ui.rv`. Intersect in the parent’s content coordinates before translating into screen pixels. Keep the offset into the original control as well as the visible rectangle. This avoids signed coordinates and supports a full-width `int` extent. Parent-first order and disjoint siblings let one forward pass refresh descendants. Wheel movement consumes distance inside out. Drag deltas use the initial thumb position to avoid rounding drift.

`ui.enable` delegates field state to the form. Panel buttons keep a
separate disabled set by name so `replace` can preserve them and take
the replacement form's field states. Keep disabled hit blocking in both
`ui.hit` and `ui.view_hit`. `_activate` also checks availability because
Enter can reach a submit button without focusing it. Exercise
`test_ui_enabled_controls` and `test_ui_view_enable` with
`python3 tools/contracts.py stdlib.ui_input stdlib.ui_view --stage 2`.

`native/lantern/view.rv` draws full controls directly. For a partial control it draws at a negative local origin into a transparent frame and freezes just the visible region. This keeps the text grid, slider inset and pointer coordinates aligned. `tests/programs/lantern/lantern.rv` compares five crops against an unscrolled panel.

Run `python3 tools/contracts.py stdlib.ui stdlib.layout stdlib.forms stdlib.datagrid --stage 2 --cases 256`. With the [Lantern SDK](lantern.md) run `build/lantern-local/rustv1 test examples/lantern/loop_room.rv` and replay `examples/lantern/loop_room.json`. Frame 22 supplies `docs/assets/loop-room.png`. The recording exercises both axes, validation, typing, notes, save and revert. The two pane sources must stay under 32 KiB each for the Playground.

## Desktop menus and modal forms

`core/ui/ui_overlay.rv` keeps one immutable view per layer. Closing a dialog restores the underlying view's focus, selection and scroll position. Opening a menu releases captures, including held scrollbar thumbs. Route an event only once. A choice opens before the panel's default cycle action, so Escape cannot commit a different value. `chosen`, `closed` and panel actions last for one update. The paint code in `native/lantern/view.rv` suppresses underlying clipboard shortcuts while the menu owns input.

Keep the source after `ui_view.rv` in compiler, portable, Playground and module test lists. Run `python3 tools/contracts.py stdlib.ui stdlib.ui_view --stage 2 --cases 256`. The window checks in `tests/programs/lantern/lantern.rv` cover one-pixel rows and dialog paint order. Run `build/lantern-local/rustv1 test examples/lantern/tern_atlas.rv` and use its [replay](../docs/lantern.md#edit-a-chart-in-tern-atlas) to check the browser. The editor processes every event and reuses the previous frame when the visible state is unchanged.

## Virtual tables

`core/datagrid/datagrid.rv` stores row indices and the geometry of one heading per column. Keep the scroll range in rows. Multiplying the full count by a stride would exclude large virtual sources. `window` bounds the last page before adding the first index. The scrollbar uses a full-width quotient and keeps the original row on a press and release at the same pixel. `order` sorts indices with an explicit tie break in either direction.

`native/lantern/table.rv` shares the event conversion and fixed character grid in `native/lantern/panel.rv`. It checks row and column counts before painting. [Signal Desk](../docs/lantern.md#inspect-rows-in-a-virtual-table) keeps the displayed row index separate from the pinned record ID. Give one widget at a time keyboard traversal.

Run `python3 tools/contracts.py stdlib.datagrid stdlib.ui stdlib.layout`. Run `make check-lantern` for the [Lantern SDK](lantern.md) checks. Keep the 976 × 536 surface in both replays under the Playground's 524,288 pixel limit. Set `RUSTV_LANTERN_REPLAY=examples/lantern/signal_desk.json` and a fresh `RUSTV_LANTERN_PREVIEW_FILE`. The last frame shows six selected cells across rows 93 to 95 and Reed Cove at 04:00. Check the same recording in both web exports.

`core/datagrid/datagrid_edits.rv` keeps drafts in a separate bounded
store keyed by the stable application row ID and column. Never use a
viewport offset as a row ID. Check the underlying key and value before
consuming a revision and persist with a matching condition. Run
`python3 tools/contracts.py stdlib.datagrid_edits --stage 2` to exercise
the last valid virtual row, repeated Enter and stale validation.

`review` captures the entire edit state so that a late validation result
or an edit to a different cell invalidates the batch. `apply_batch`
indexes only changed keys. It verifies every match and original before
replacing any value. Always keep the returned state with the updated
values and inverse. Reusing old inputs defeats revision checks.
`test_grid_batch_conflicts` covers stale reviews, duplicates and stale
undo. Signal Desk sorts saved speeds with the source index as the tie
breaker, even after undo. Replay `signal_desk_review.json` to exercise
nine drafts, both review pages and the last batch's undo and redo.

`reconcile` keeps only the keys from the reviewed writes. `resolve_batch`
rechecks all of them, including agreements, and ties each choice to the
three compared values. The inverse restores the displaced saved values.
Signal Desk checks the full slot again after comparison and uses
`storage.replace_versioned` under the disk write lock before publishing.
Browser tabs hold separate snapshots. `make check-lantern` runs the model
and save-race tests in `tests/programs/lantern/signal_desk_save.rv` under
a temporary storage root so the single-file app fits the Playground.

## Pen and pointer input

`core/strokes/strokes.rv` has no renderer dependency. Keep original ticks in
`at_time` so rounding a large absolute timestamp through a float never
changes it. For distance, clipping and nearest-point queries, `_time`
takes the two components of the ratio. Rounding 3/10 first can move the
midpoint between ticks 1 and 2 to the earlier tick. Use the significands
with `math.mul_div` to round the wide product once. A two-point stroke
or stationary press has an exact interval count, so `_sample_tick`
uses integer division. Distance sampling resolves stationary presses by time, then
by sample order. `clip` splits at every exit, including an excursion
that re-enters at the exact same position. Simplification uses an
explicit stack and keeps pending samples when the distance-test budget
runs out. This trades compression for a bound on processing time while
preserving the requested error bound.

Run `python3 tools/contracts.py stdlib.strokes --stage 2 --cases 256`.
`tests/contracts/stdlib/strokes.rv` checks distance and pressure interpolation,
repeated ticks, clipping at corners, resampling, hit tests and bounds.
Use `--replay 0` for half ticks, thirds of the full tick range, tiny
fractions, the 65,536-sample limit and the 4,194,304-step budget in
`simplify`. The alternating pressure fixture forces a split after the
first sample in each interval. A repeated tail distinguishes the fallback
from ordinary simplification.

## Signal plots

`core/plot/plot.rv` keeps coordinates independent of the renderer. Windows
are half open and refer to the original recording. Keep projection and
pointer rounding in sync. The integer inverse of the pixel map bounds
each group, splitting at gaps even inside one column. Return first,
minimum, maximum and last in temporal order without duplicate indices.
Compute triggers and statistics on the source to retain narrow features.

Run `python3 tools/contracts.py stdlib.plot --stage 2 --cases 512 --seed 571250 --sdk-coverage --timeout 1200`
for projection against a forward scan, zoom anchoring, discontinuities,
extreme scale bounds and [capacity checks](../docs/contract-tests.md#check-plot-limits).
Replay `2` checks a window where normalizing and restoring the sum of
squares rounded the RMS one binary64 step below the smallest magnitude.
Track that minimum during the existing scan, including for mixed signs.
Keep the result at least as large as the absolute mean.
See [the plot guide](../docs/api/plot.md).

### Trace Scope

`examples/iot/trace_report.rv` converts the same bounded file to a
summary, CSV or checked text. Each transfer line fits the browser
text input. `examples/lantern/trace_scope.rv` collects lines and
replaces the plot after `sensors.trace_import` succeeds. Plot
windows use indices so a changing sample rate never fabricates
elapsed time. Filter each run separately and export raw samples.
Run `build/rustv1 test examples/iot/trace_report.rv` and, after
`make compiler-lantern`, `build/lantern-local/rustv1 test examples/lantern/trace_scope.rv`.
See [the walkthrough](../docs/boards.md#inspect-a-recording).

## Tiled RGBA enlargement

`core/resample/resample.rv` uses the scalar kernels with half-pixel centers and
clamped input indices. Keep coordinates in the complete image when deriving
weights. Cropping first can change a tie at a fractional scale phase. Accumulate
taps in row order in F64, normalize once, then sharpen the rounded RGB bytes in
F32 using one extra output pixel at internal edges. Only the requested input
support gets a sample table. The result uses the same packed words as
`image_from_pixels`, so synchronous hosts have no dependency on graphics.

For a full nearest-neighbor result, `core/raster/raster_resize.rv` can write
the output bytes directly. Expand three input rows at most, keeping channels
in separate 16-bit lanes during summation. Keep the half-up rounding test
for exact ties when changing the conversion back to RGBA8.

Run `python3 tools/contracts.py stdlib.resample stdlib.raster --stage 2` for the scalar
comparison, cropped and whole-image equivalence, overflow and length checks.
The zoom trials supply regions larger than the required support with nonzero
origins for every filter, comparing against the same tile from the full source
to exercise crop offsets and input-row stride together.
`tests/programs/media/resample.rv` also checks a cropped half-rounding case in
the playground, and `tests/browser/docs_worker.cjs` checks sharpened bytes and
invalid strength through the worker bridge. Run `make docs` followed by
`printf '[]' | node tests/browser/docs_worker.cjs` for both browser paths.

## Digital filters

`core/dsp/dsp.rv` keeps normalized, real second-order sections separate from
per-channel delay state. Filter order and arithmetic stay fixed across
packet boundaries. Only `process_pcm` rounds outputs to single precision.
Keep the source in the synchronous, portable and playground lists when
changing the module. The [filter guide](../docs/api/dsp.md) records the
coefficient signs, frequency units and padding rules.

Run `python3 tools/contracts.py stdlib.dsp stdlib.pcm stdlib.resample`.
For generated response and overflow checks, run
`python3 tools/contracts.py stdlib.dsp stdlib.dsp_frames --seed 837956 --cases 1024 --sdk-coverage`.
Keep the moving-average reference independent of the implementation.
Exercise overflow in the initial state, the forward pass and the reverse
pass separately, including a finite sample that overflows binary32.
Link `_frames` directly in `stdlib.dsp_frames` to exercise length guards
including unpadded and padded frame counts without allocating the samples.
The tests compare a separate direct-form recurrence, whole and chunked
signals, endpoint extension and transfer functions. For independent
checks use rows from `dsp.coefficients` with SciPy `sosfilt` and
`sosfiltfilt(padtype="odd", padlen=19)`. The order 1–32 Butterworth
comparison used the same cutoff and sample rate for both designs.
Compare the response or the output, since pole pairing and gain
distribution across rows can differ.

## Sensor and protocol state

Embedded MQTT imports `encoding`. `core/encoding/encoding.rv` supplies conversions
and `core/bytes/encoding_sync.rv` supplies the UTF-8 adapters without SDK calls.
Keep the parser's exclusions and `tools/target_matrix.py` aligned. Embedded
code excludes digest and decryption APIs. Include `encoding` in the partial
import lists in `compiler/entrypoints.rv` and the Rust seed
`Libraries::standalone_entry` because native callers can still use the rest
of the module.

`core/devices/devices.rv` takes explicit clock and input samples. Poll a wrapping
clock in less than half a cycle to distinguish a wrap from a backwards
jump. `core/wire/wire.rv` bounds the unfinished COBS or SLIP frame and drops
an overrun up to the next delimiter. `core/mqtt/mqtt.rv` separates byte decoding
from the client session so both run on all targets. MQTT protocol errors
invalidate the stream. Keep outgoing identifiers until the final receipt.
Incoming QoS 2 publications wait for PUBREL to prevent duplicate delivery.
The fields of `mqtt.Packet` are public. Keep `_check_publication` shared
between `publish` and `_incoming` so edits after parsing cannot bypass
wire limits. Check the topic before subtracting its byte length and the
fixed fields from `LIMIT`. The packet limit counts field headers while
the in-flight memory budget counts only topics and payloads. Rebuild
all stages and run `python3 tools/contracts.py stdlib.mqtt stdlib.mqtt_session --stage 2 --seed 1093139 --cases 256`.

See [Modbus on boards and desktop](bare-metal.md#modbus-on-boards-and-desktop)
for the shared protocol code and the smaller AVR subset. The
[standard module list](../docs/capabilities.md#find-a-library) and
[embedded table](../docs/embedded.md#scope) cover different targets. Run
`python3 tests/sdk/sdk_cli.py` and `python3 tests/stages/module_targets.py`
after changing either list.

`core/sensors/sensors.rv` separates I²C command plans from checked reply decoding.
SHT3x and SHT4x share framing but use different humidity scaling. The
1-Wire CRC processes the low bit first. The 280-series compensation curves
share the signed, truncated fine temperature. Keep the register order
and packed signed humidity fields covered by the reference and generated
tests. `examples/iot/climate_log.rv` validates an entire capture before
opening its CSV destination, so a damaged reading cannot replace a report.
The example uses SLIP with no added packet CRC because each word has its own.

`core/arduino/sensors_trace.rv` reads the packets from `examples/arduino/trace.rv`.
Keep both the independent six-word checks and the round trip in
`tests/programs/arduino/arduino_qemu.rv`. The streaming reader reports damaged packets,
while the file reader rejects them. Counter deltas at least half a cycle
cannot establish forward order. Split runs there and on changes to the
sampling mode or period. RVADC1 checks the Base64 body because repeating
the packet CRC over complete framed data can miss reordering.

Run `python3 tools/contracts.py stdlib.sensor_trace --stage 2 --cases 256 --seed 164639 --sdk-coverage`.
`adc_stream` in `tests/contracts/stdlib/sensor_trace.rv` assembles escaped
frames with a four-bit CRC table independently of `wire.frame`. Keep a
real sample at the start of the maximum-size fixtures. Legal END padding
then isolates the byte limits from the per-read frame limit.

Run `build/rustv1 test tests/contracts/support.rv tests/contracts/stdlib/{devices,sensors,sensor_trace,wire,mqtt}.rv`.
Coverage includes repeated wraps, serial split points, damaged frame
recovery, packet lengths and both directions of a persistent QoS 2 session.
For interoperability, run a loopback Mosquitto broker on a spare port and
`build/rustv1 run examples/iot/sensor_node.rv -- 1883` with that port.
Mosquitto 2.0.21 echoed ADC readings 113, 510 and 913 at QoS 0, 1 and 2.
The node uses a recorded input sequence and does not access a physical ADC.

## Checkpoints and image export

Use `compression.unxz` for XZ-wrapped data with one LZMA2 filter per
block. The framing pass in `core/compression/xz.rv` derives exact block
sizes from verified indexes. Keep the byte limit shared across streams
and the dictionary local to a block. The writer uses small independent
chunks so its output bound also holds for incompressible data. The
native and portable source lists are in `mk/library.mk` and
`tools/sdk_packages.py`.

JPEG quality 75 must preserve the quantization tables of the original
writer. The DCT reads the same scaled values written into the header.
Run `python3 tools/contracts.py stdlib.compression stdlib.raster_jpeg --stage 2 --cases 256`
after building the SDK. The fixtures cover independent XZ streams,
block sizes, padding, checksum failures and JPEG quality endpoints.
