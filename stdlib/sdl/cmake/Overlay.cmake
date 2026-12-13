# Keep platform state and backend dispatch in C, replacing only the
# selected ranges in the build directory.
# Refuse a changed source even when all the marker strings still match.
function(rustv_source_begin relative sha256)
    set(input "${SDL3_SOURCE_DIR}/src/${relative}")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${input}")
    file(SHA256 "${input}" actual)
    if(NOT actual STREQUAL sha256)
        message(FATAL_ERROR "Unexpected SDL source ${relative} (${actual}). Review the RustV port before updating SDL.")
    endif()
    file(READ "${input}" original)
    set(rv_source "${original}" PARENT_SCOPE)
    set(rv_input "${input}" PARENT_SCOPE)
endfunction()

function(rustv_replace first next adapter)
    string(FIND "${rv_source}" "${first}" pos)
    if(pos EQUAL -1)
        message(FATAL_ERROR "Missing SDL start marker ${first}")
    endif()
    string(SUBSTRING "${rv_source}" 0 ${pos} before)
    string(SUBSTRING "${rv_source}" ${pos} -1 remaining)
    if(next STREQUAL "")
        set(after "")
    else()
        string(FIND "${remaining}" "${next}" end)
        if(end LESS 1)
            message(FATAL_ERROR "Missing SDL end marker ${next}")
        endif()
        string(SUBSTRING "${remaining}" ${end} -1 after)
    endif()
    if(adapter)
        set(replacement "#include \"${adapter}\"\n\n")
    else()
        set(replacement "")
    endif()
    set(rv_source "${before}${replacement}${after}" PARENT_SCOPE)
endfunction()

function(rustv_source_end name)
    set(output "${rustv_gen}/${name}.c")
    set(filtered "/* Altered for the independent RustV-SDL port. */\n${rv_source}")
    if(EXISTS "${output}")
        file(READ "${output}" previous)
    endif()
    if(NOT previous STREQUAL filtered)
        file(WRITE "${output}" "${filtered}")
    endif()
    get_filename_component(dir "${rv_input}" DIRECTORY)
    set_source_files_properties("${rv_input}" PROPERTIES HEADER_FILE_ONLY TRUE)
    set_source_files_properties("${output}" PROPERTIES INCLUDE_DIRECTORIES "${dir};${rustv_port}/adapter")
    set(rustv_overlays ${rustv_overlays} "${output}" PARENT_SCOPE)
endfunction()

file(MAKE_DIRECTORY "${rustv_gen}")
rustv_source_begin(time/unix/SDL_systime.c a461ed2d54ce3d395e356c7ab8c75168f5410252eb9366ef9007f920bd43b680)
rustv_replace("bool SDL_TimeToDateTime(" "#endif // SDL_TIME_UNIX" rv_systime.h)
rustv_source_end(RustV_systime)

rustv_source_begin(timer/SDL_timer.c c7092989829f2470a582e1fde9bcc65db72446b8be0da45969da98aaecf4e197)
rustv_replace("#ifdef USE_128BIT_MATH" "#if defined(SDL_TIMER_WINDOWS)" rv_tick_state.h)
rustv_replace("void SDL_InitTicks(void)" "" rv_ticks.h)
rustv_source_end(RustV_timer)

rustv_source_begin(render/SDL_render.c 6338807b452872ed180b60454d4e0dd5ab645469be6545b3944b22ffdb9fc312)
rustv_replace("static void UpdatePixelViewport(" "static bool QueueCmdSetViewport(" rv_viewport.h)
rustv_replace("static void UpdatePixelClipRect(" "static bool QueueCmdSetClipRect(" "")
rustv_replace("static void UpdateLogicalPresentation(SDL_Renderer *renderer)\n{"
              "bool SDL_SetRenderLogicalPresentation(" rv_presentation.h)
rustv_replace("static bool SDL_RenderVectorFromWindow(" "bool SDL_ConvertEventToRenderCoordinates(" rv_coordinates.h)
rustv_replace("// Predefined blend modes" "#ifndef SDL_RENDER_DISABLED" "")
rustv_replace("static SDL_BlendMode SDL_GetShortBlendMode(" "bool SDL_SetRenderVSync(" rv_blend.h)
rustv_source_end(RustV_render)

# Keep SDL's allocation, caches, fixed coefficient tables and surface maps.
rustv_source_begin(video/SDL_pixels.c 50cd87d019dc1c1f4f405a9b1b188199f59c6250d10765f92a3034131d5f44e7)
rustv_replace("bool SDL_GetMasksForPixelFormat(" "static SDL_InitState SDL_format_details_init" rv_formats.h)
rustv_replace("static bool SDL_InitPixelFormatDetails(" "const SDL_PixelFormatDetails *SDL_GetPixelFormatDetails(" "")
rustv_replace("void SDL_Get8888AlphaMaskAndShift(" "SDL_Palette *SDL_CreatePalette(" rv_color.h)
rustv_replace("void SDL_DitherPalette(" "Uint8 SDL_LookupRGBAColor(" rv_palette.h)
rustv_replace("// Tell whether palette is opaque" "bool SDL_ValidateMap(" "")
rustv_source_end(RustV_pixels)

rustv_source_begin(video/SDL_surface.c 3f452f71f4c8e208a37dbbafd51f4d11508d1e899510cdba96add3e547930d9a)
rustv_replace("static bool SDL_FlipSurfaceHorizontal(" "bool SDL_FlipSurface(" rv_surface.h)
rustv_replace("static void SDL_PremultiplyAlpha_AXYZ8888(" "static bool SDL_PremultiplyAlphaPixelsAndColorspace(" "")
rustv_source_end(RustV_surface)

# Keep the SDL_gfx notice, guard rows, surface ownership and blend modes.
rustv_source_begin(video/SDL_rotate.c 5cfd02459d7bbc384564331dc2883a3ee67525c58a55c7eccd340440e283d10d)
rustv_replace("// rotate (sx, sy)" "SDL_Surface *SDLgfx_rotateSurface(" rv_rotate.h)
rustv_replace("    double sangleinv, cangleinv;" "    // Sanity check" "")
rustv_replace("    // Calculate target factors" "    // Alloc space" "")
rustv_replace("    /* check if the rotation" "    // Unlock source surface" rv_rotate_copy.h)
rustv_source_end(RustV_rotate)

# SDL keeps device state. Frame conversion and channel mapping run in
# RustV. Release both channel map copies after queue callbacks have run.
rustv_source_begin(audio/SDL_audiocvt.c 4bfcf6cdab1af144dee9733770b1116a1859ba5d62294bbc4669278c468de9a4)
rustv_replace("#ifdef SDL_SSE3_INTRINSICS" "static bool SDL_IsSupportedAudioFormat(" "")
rustv_replace("bool SDL_ChannelMapIsBogus(" "// Calculate the largest frame size" "")
rustv_replace("static Sint64 GetAudioStreamResampleRate(" "static bool UpdateAudioStreamInputSpec(" rv_audio_time.h)
rustv_replace("static Sint64 NextAudioStreamIter(" "static Sint64 GetAudioStreamAvailableFrames(" "")
rustv_replace("    SDL_DestroyAudioQueue(stream->queue);" "    SDL_DestroyMutex(stream->lock);" rv_audio_release.h)
rustv_source_end(RustV_audiocvt)

# Keep linked chunks, pooled allocations and buffer release callbacks in SDL.
rustv_source_begin(audio/SDL_audioqueue.c 600812aa72c3ae3d5af01227d5291ef47958066f743d81999457a7d4906df4f6)
rustv_replace("static size_t WriteToAudioTrack(" "void *SDL_BeginAudioQueueIter(" rv_audio_queue.h)
rustv_replace("size_t SDL_NextAudioQueueIter(" "" "")
rustv_source_end(RustV_audioqueue)

# Keep device I/O, storage, locking, Unicode fallback and event delivery in
# SDL. Decode, match, scale, label and sample controller mappings in RustV.
rustv_source_begin(joystick/SDL_gamepad.c 4f88ce1abfc0f556a2d92e024eaafd765b9843a7c7c9a0c66882350e72d06335)
rustv_replace("static bool HasSameOutput(" "/* The joystick layer will _also_ send events" rv_gamepad.h)
rustv_replace("SDL_GamepadType SDL_GetGamepadTypeFromString(" "const char *SDL_GetGamepadStringForType(" "")
rustv_replace("SDL_GamepadAxis SDL_GetGamepadAxisFromString(" "const char *SDL_GetGamepadStringForAxis(" "")
rustv_replace("static SDL_GamepadButton SDL_PrivateGetGamepadButtonFromString(" "const char *SDL_GetGamepadStringForButton(" rv_mapping.h)
rustv_replace("static bool SDL_PrivateParseGamepadElement(" "static void SDL_UpdateGamepadType(" "")
rustv_replace("static SDL_GamepadFaceStyle SDL_GetGamepadFaceStyleFromString(" "static void SDL_UpdateGamepadFaceStyle(" "")
rustv_replace("bool SDL_GamepadHasAxis(" "SDL_GamepadButtonLabel SDL_GetGamepadButtonLabelForType(" "")
rustv_source_end(RustV_gamepad)

# Keep queue links, locking, wakeups, callbacks and atomic stores in SDL.
rustv_source_begin(events/SDL_events.c 072576aed2027797079a92dfe1d2610f67afeb70dab90262866158576a7630b8)
rustv_replace("static int SDL_PeepEventsInternal(" "int SDL_PeepEvents(" rv_event_read.h)
rustv_replace("void SDL_SetEventEnabled(" "void SDL_SendAppEvent(" rv_event_enable.h)
rustv_source_end(RustV_events)

# Translate the state updates before the event is queued. SDL still
# owns the window, runs watchers and checks its lifetime after dispatch.
rustv_source_begin(events/SDL_windowevents.c b615e1681e9407c48dee3e86b7f9af6dc5c1a234eaf555c610aa6a67424137c3)
rustv_replace("static bool SDLCALL RemoveSupersededWindowEvents(" "    // Ensure that the window is still valid," rv_window_event.h)
rustv_source_end(RustV_windowevents)

# SDL owns custom layout tables, string lifetimes and the platform queue.
rustv_source_begin(events/SDL_keymap.c f951ea707dedbb57d59d57548c3ed62e6bb0d4917fb7caa8a74b52d07efa8c4e)
rustv_replace("static SDL_Keymod NormalizeModifierStateForKeymap(" "void SDL_SetKeymapEntry(" rv_keymap.h)
rustv_replace("SDL_Keycode SDL_GetKeymapKeycode(" "SDL_Scancode SDL_GetKeymapScancode(" "")
rustv_replace("static const SDL_Keycode normal_default_symbols" "static const char *SDL_scancode_names" "")
rustv_replace("SDL_Keycode SDL_GetKeyFromName(" "" rv_keyname.h)
rustv_source_end(RustV_keymap)

rustv_source_begin(events/SDL_keyboard.c 4086cf93f5b4019e90b674450d889b585ea8bbd9b596716288034770b45af0dd)
rustv_replace("static SDL_Keycode SDL_ConvertNumpadKeycode(" "SDL_Scancode SDL_GetScancodeFromKey(" rv_keyboard.h)
rustv_replace("        // Drop events that don't change state" "        keycode = SDL_GetKeyFromScancode(scancode, keyboard->modstate, true);" rv_key_event.h)
rustv_replace("    // Update modifiers state if applicable" "    // Post the event, if desired" rv_key_modifiers.h)
rustv_source_end(RustV_keyboard)

# OS cursor hooks, focus, event filters and delivery stay on the SDL side.
rustv_source_begin(events/SDL_mouse.c 29b8bc37daf766170aeef707116d752aa0edcd2bc9c3f687e66389c74c333f25)
rustv_replace("bool SDL_MousePositionInWindow(" "static bool SDL_UpdateMouseFocus(" rv_pointer.h)
rustv_replace("static void ConstrainMousePosition(" "static void SDL_PrivateSendMouseMotion(" "")
rustv_replace("    if (relative) {\n        if (mouse->relative_mode)" "    // Move the mouse cursor, if needed" rv_motion.h)
rustv_replace("    if (clicks < 0) {" "    // Post the event, if desired" rv_click.h)
rustv_replace("        float integer_x, integer_y;" "        if (!mouse->relative_mode || mouse->warp_emulation_active)" "")
rustv_replace("        mouse->residual_scroll_x = SDL_modff" "        SDL_PushEvent(&event);" rv_wheel.h)
rustv_source_end(RustV_mouse)

# Keep ownership of SDL's locked device list and the event queue in C.
rustv_source_begin(events/SDL_touch.c 6ade404131b37a944b103ac327fea673f0b9ef098b1f33e9b1a6abff8236c2dc)
rustv_replace("// for mapping touch events to mice" "// Public functions" "")
rustv_replace("void SDL_SendTouch(" "void SDL_DelTouch(" rv_touch.h)
rustv_source_end(RustV_touch)

rustv_source_begin(events/SDL_pen.c 59ee4f3c7c39ec19c7f27df65694ca51404ee9aacf5e223193de3896f99a767e)
rustv_replace("SDL_PenCapabilityFlags SDL_GetPenCapabilityFromAxis(" "SDL_PenID SDL_AddPenDevice(" rv_pen.h)
rustv_replace("void SDL_SendPenTouch(" "void SDL_SendPendingPenProximity(" "")
rustv_source_end(RustV_pen)

# Preserve SDL's platform backends and ownership of custom stream callbacks.
rustv_source_begin(io/SDL_iostream.c b9c4e6d5af4dc93855af42a418a64bc5bd0bc66afee2aa4e8762bd8269b1a0c4)
rustv_replace("typedef struct IOStreamMemData" "// Functions to create SDL_IOStream structures" "")
rustv_replace("SDL_IOStream *SDL_IOFromMem(" "SDL_IOStatus SDL_GetIOStatus(" rv_memory_io.h)
rustv_replace("void *SDL_LoadFile_IO(" "void *SDL_LoadFile(" rv_file_io.h)
rustv_replace("bool SDL_SaveFile_IO(" "bool SDL_SaveFile(" "")
rustv_replace("bool SDL_ReadU8(" "" rv_endian_io.h)
rustv_source_end(RustV_iostream)
