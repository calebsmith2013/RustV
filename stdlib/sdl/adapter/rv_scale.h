// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


// The surface adapter holds the locks. All offsets and row lengths have
// been computed by RustV from the full surfaces and the requested crops.
static bool RustV_Stretch(SDL_Surface *src, rv_SdlPlane source, rv_SdlRect crop,
                          SDL_Surface *dst, rv_SdlPlane target, rv_SdlRect area, bool linear)
{
    const SDL_PixelFormat format = dst->format;
    const rv_SdlStretchWindow s = rv_sdl_stretch_window(source, crop, format);
    const rv_SdlStretchWindow d = rv_sdl_stretch_window(target, area, format);
    if (!src->pixels || !dst->pixels || !s.p_length || !d.p_length ||
        s.p_offset + s.p_length > PTRDIFF_MAX || d.p_offset + d.p_length > PTRDIFF_MAX) {
        return SDL_SetError("Invalid surface storage");
    }

    RustV_View input = { (const Uint8 *)src->pixels + s.p_offset, s.p_length };
    const RustV_Buffer output = { (Uint8 *)dst->pixels + d.p_offset, d.p_length };
    const uintptr_t a = (uintptr_t)input.data, b = (uintptr_t)output.data;
    const bool shared = a < b ? b - a < input.size : a - b < output.size;
    void *snapshot = NULL;
    if (shared) {
        // A write could otherwise replace a sample needed by a later row.
        snapshot = SDL_malloc((size_t)input.size);
        if (!snapshot) return false;
        SDL_memcpy(snapshot, input.data, (size_t)input.size);
        input.data = snapshot;
    }

    bool ok;
    if (linear) {
        bool precise = false;
#ifdef SDL_SSE2_INTRINSICS
        precise = SDL_HasSSE2();
#endif
#ifdef SDL_NEON_INTRINSICS
        precise = precise || SDL_HasNEON();
#endif
        ok = rv_sdl_bilinear(input, s.p_pixels, output, d.p_pixels, precise, true);
    } else if (SDL_BITSPERPIXEL(format) < 8) {
        const rv_SdlBitmap bits = { SDL_BITSPERPIXEL(format),
                                    SDL_PIXELORDER(format) == SDL_BITMAPORDER_4321, s.p_leading };
        ok = rv_sdl_scale_indices(input, s.p_pixels, bits, output, d.p_pixels, d.p_leading);
    } else {
        ok = rv_sdl_nearest(input, s.p_pixels, output, d.p_pixels, SDL_BYTESPERPIXEL(format), true);
    }
    SDL_free(snapshot);
    return ok || SDL_SetError("Invalid surface storage");
}
