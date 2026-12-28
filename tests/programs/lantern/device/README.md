# Renderer and input tests

These native RustV programs work with the same byte buffers and device
bindings as a game. Run `make check-render-fixtures` from the RustV root
with RustV-SDL initialized. The build translates the test sources under
`build/tests/lantern/` without Cargo. A window and a GPU are unnecessary.

| Source | What the test compares |
| --- | --- |
| [polygons.rv](polygons.rv) | Per-pixel ray crossings against renderer spans in both windings, then 2,592 pairs of adjacent triangles against half-open rectangles |
| [mesh.rv](mesh.rv) | Padded textured surfaces against independent vertex and blending calculations, including an invalid later triangle |
| [ink.rv](ink.rv) | Box and point coverage, blend modes, clipping and failure without partial painting |
| [pixels.rv](pixels.rv) | All half-float encodings, signed zero, scratch sizes and rejected buffer spans |
| [contacts_device.rv](contacts_device.rv) | Touch, pen, focus, text previews, scaled candidate positions and committed text across SDL recording and replay |

Run `make check-lantern` with the game build prerequisites for the contact
test. The build launches each pass in its own process with the SDL dummy
drivers. The test queues events through the installed SDL ABI, then
compares the input seen by the game callbacks during replay.
