# Lantern game development

Use `use lantern;` to draw frames, handle player input and build interactive programs. These shared algorithms run alongside the engine bindings in the native and web hosts.

[API guide](../../docs/api/lantern.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Start a sketch | `lantern.sketch` |
| Draw a badge and a trail | `lantern.backdrop`, `lantern.center`, `lantern.pointer` |
| Draw a burst of light | `lantern.burst`, `lantern.draw_burst` |
| Sample a burst | `lantern.sparks` |
| Float embers over a campfire | `lantern.emitter`, `lantern.draw_emitter` |
| Sample a continuous stream | `lantern.particles` |
| Draw a pixel and keep a copy | `lantern.frame`, `lantern.clear`, `lantern.fade` |
| Build a layered panel | `lantern.width`, `lantern.height`, `lantern.gradient` |
| Sketch a landscape | `lantern.blend_rounded_rect`, `lantern.rounded_outline`, `lantern.rounded_shadow` |
| Fit a title and a caption | `lantern.measure`, `lantern.text`, `lantern.typeface` |
| Draw a proportional label in a cell | `lantern.font`, `lantern.font_stack_supported`, `lantern.font_stack` |
| Keep the caret visible in a narrow field | `lantern.line_layout`, `lantern.line_index` |
| Light a night garden | `lantern.illuminate`, `lantern.glow`, `lantern.grade` |
| Recolor a sprite with a fragment shader | `lantern.shade` |
| Turn a pixel grid into a sprite | `lantern.pixel_art`, `lantern.pattern`, `lantern.rgba_sprite` |
| Queue a landing animation | `lantern.animator`, `lantern.play_animation`, `lantern.restart_animation` |
| Choose poses from a sheet | `lantern.sheet`, `lantern.animate`, `lantern.flip_sprite` |
| Draw the current pose | `lantern.animation_sprite` |
| Move a point in two dimensions | `lantern.sub`, `lantern.normalize`, `lantern.scale` |
| Constrain motion and detect contact | `lantern.dead_zone`, `lantern.limit_length`, `lantern.move_toward` |
| Keep a map under the pointer | `lantern.camera_valid`, `lantern.fit_camera`, `lantern.world_to_screen` |
| Draw a sprite through a camera | `lantern.draw_world` |
| Pick a button on a shared edge | `lantern.rect_valid`, `lantern.translate_rect`, `lantern.rect_center` |
| Stop a sprite at a thin wall | `lantern.sweep_rect`, `lantern.reflect`, `lantern.clip_rect` |
| Slide or bounce through a frame | `lantern.rect_against`, `lantern.move_rect` |
| Jump from a ledge | `lantern.platformer`, `lantern.platform_defaults`, `lantern.step_platformer` |
| Switch scenes during a fade | `lantern.scene`, `lantern.change_scene`, `lantern.advance_scene` |
| Pause a sliding scene | `lantern.scene_stack`, `lantern.push_scene`, `lantern.pop_scene` |
| Pick and paint a tile | `lantern.tile_at`, `lantern.tile_index`, `lantern.tile_cell` |
| Turn tiles into platforms | `lantern.tile_walls` |
| Paint a tile map | `lantern.tile_map`, `lantern.draw_map`, `lantern.pick_map` |
| Draw and pick a grid of values | `lantern.tiles_for`, `lantern.tile_bounds`, `lantern.grid_tile` |
| Recolor a butterfly | `lantern.palette_sprite`, `lantern.grid_sprite` |
| Make a pair of wings | `lantern.pixel_grid`, `lantern.grid_image` |
| Trace a walk on a board | `lantern.routes_for`, `lantern.tile_path` |
| Route around a blocked cell | `lantern.routes_to`, `lantern.grid_distance`, `lantern.grid_next_step` |
| Check grid indices and neighbors | `lantern.grid_index`, `lantern.grid_neighbor` |
| Measure alignment | `lantern.dot`, `lantern.vec2_dot` |
| Follow a three-dimensional segment | `lantern.sub3`, `lantern.normalize3`, `lantern.scale3` |
| Cross midnight and sample dawn | `lantern.world_clock`, `lantern.clock_advance`, `lantern.day_cycle` |
| Save a calendar position | `lantern.clock_defaults`, `lantern.clock_position`, `lantern.clock_hour` |
| Place an object on a terrain triangle | `lantern.terrain_valid`, `lantern.terrain_coordinate`, `lantern.terrain_height` |
| Pick the near side of a ridge | `lantern.clip_ray_axis`, `lantern.ray_crossing`, `lantern.ray_terrain` |
| Test a point against a box | `lantern.finite3`, `lantern.aabb_valid`, `lantern.aabb_contains` |
| Stop a moving box at a wall | `lantern.axis3`, `lantern.along_axis3`, `lantern.ray_aabb` |
| Slide a box along a shelf | `lantern.aabb_axis_limit`, `lantern.clip_aabb`, `lantern.translate_aabb` |
| Walk off a ledge | `lantern.walk_heading`, `lantern.walk_velocity`, `lantern.walk_support` |
| Measure signed distance from a plane | `lantern.cross`, `lantern.dot3`, `lantern.plane_new` |
| Share an action across devices | `lantern.action`, `lantern.axis`, `lantern.action_prompt` |
| Adapt movement to a player | `lantern.rebind`, `lantern.move_bindings`, `lantern.bound_movement` |
| Steer a marker in a window | `lantern.window`, `lantern.with_icon`, `lantern.run` |
| Edit a form in a window | `lantern.panel_input`, `lantern.panel_style`, `lantern.draw_panel` |
| Scroll in a window | `lantern.view_input`, `lantern.draw_view` |
| Draw a scaled form | `lantern.display_input`, `lantern.display_style`, `lantern.draw_display` |
| Put a dialog above a form | `lantern.desktop_input`, `lantern.draw_desktop`, `lantern.draw_popup` |
| Browse a table | `lantern.table_input`, `lantern.draw_table` |
| Choose from a menu | `lantern.menu`, `lantern.menu_step`, `lantern.menu_input` |
| Touch, pens and gestures | `lantern.contacts`, `lantern.gesture` |
| Pinch and turn a map | `lantern.gesture_camera` |
| Inspect gamepad input | `lantern.left_stick`, `lantern.right_stick`, `lantern.gamepad_axis` |
| Edit a name | `lantern.edit_text` |
| Edit a selection with the keyboard | `lantern.edit_line` |
| Copy from a read-only view | `lantern.copy_selection` |
| Capture typed characters | `lantern.set_text_input` |
| Control native window devices | `lantern.set_fullscreen`, `lantern.set_maximized`, `lantern.minimize` |
| Keep time through a long frame | `lantern.metronome`, `lantern.advance_beats` |
| Prepare notes and melodies | `lantern.pitch`, `lantern.note`, `lantern.melody` |
| Decode recorded samples | `lantern.sound`, `lantern.pcm` |
| Edit a recording | `lantern.sound_info`, `lantern.sound_slice`, `lantern.waveform` |
| Trigger short sound effects | `lantern.tone`, `lantern.noise` |
| Start and stop a looping voice | `lantern.play`, `lantern.playing`, `lantern.stop` |
| Save a texture and read it back | `lantern.texture_encode_png`, `lantern.texture_save_png`, `lantern.texture_load_png` |
| Load a PPM texture | `lantern.texture_load_ppm` |
| Construct a colored triangle | `lantern.Triangle`, `lantern.VertexColor` |
| Select connected triangles | `lantern.mesh_triangle_count`, `lantern.mesh_selection`, `lantern.mesh_triangle` |
| Pick a visible triangle | `lantern.screen_pick`, `lantern.projected_triangle` |
| Inspect a GLB mesh | `lantern.model_load_glb`, `lantern.model_position`, `lantern.model_triangle` |
| Turn a sprite about its center | `lantern.rotate_sprite`, `lantern.draw_rotated` |
| Shape a sign and a pennant with one sprite | `lantern.vertex`, `lantern.draw_mesh`, `lantern.draw_quad` |
| Tint the tiles of a sprite sheet | `lantern.cell`, `lantern.draw_cell`, `lantern.draw_region` |
| Move along a route | `lantern.route`, `lantern.bezier`, `lantern.follow` |
| Follow and pick a spline | `lantern.catmull_rom`, `lantern.sample_route`, `lantern.nearest_route` |
| Draw a packed icon | `lantern.indexed_sprite` |
| Compare two images | `lantern.ui_event`, `lantern.canvas_tile`, `lantern.blit_clip` |

## Source files

[`lantern.rv`](lantern.rv) [`lantern_animation.rv`](lantern_animation.rv) [`lantern_art.rv`](lantern_art.rv) [`lantern_burst.rv`](lantern_burst.rv) [`lantern_camera.rv`](lantern_camera.rv) [View all sources](.)

Use [the native host](../../native/README.md) for desktop bindings, [the browser host](../../web/README.md) for the web target and [the engine project](../../stdlib/lantern/) for its independent build.

## Tests

[`lantern.vectors`](../../tests/contracts/lantern/vectors.rv) · [`lantern.collision`](../../tests/contracts/lantern/collision.rv) · [`lantern.projection`](../../tests/contracts/lantern/projection.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py lantern.vectors lantern.collision lantern.projection --stage 2
```
