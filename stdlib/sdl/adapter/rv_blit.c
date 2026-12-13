// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "video/SDL_blit_copy.h"
#include "video/SDL_RLEaccel_c.h"
#include "video/SDL_blit_slow.h"
#include "video/SDL_pixels_c.h"
#include "rustv_sdl.h"
#include "rv_transfer.h"

SDL_COMPILE_TIME_ASSERT(rv_blit_flags, SDL_COPY_MODULATE_COLOR == 1 && SDL_COPY_MODULATE_ALPHA == 2 &&
                        SDL_COPY_BLEND_PREMULTIPLIED == 32 && SDL_COPY_ADD_PREMULTIPLIED == 128 &&
                        SDL_COPY_BLEND_MASK == 0x3f0 && SDL_COPY_COLORKEY == 1024);
SDL_COMPILE_TIME_ASSERT(rv_transfers, SDL_TRANSFER_CHARACTERISTICS_LINEAR == 8 &&
                        SDL_TRANSFER_CHARACTERISTICS_SRGB == 13 && SDL_TRANSFER_CHARACTERISTICS_PQ == 16);
SDL_COMPILE_TIME_ASSERT(rv_detail_layout, sizeof(SDL_PixelFormatDetails) >= 32 &&
                        offsetof(SDL_PixelFormatDetails, Ashift) == 31 && sizeof(SDL_Color) == 4);

static RustV_View palette_view(const SDL_Palette *pal)
{
    const RustV_View view = { pal ? (const Uint8 *)pal->colors : NULL,
                              pal && pal->ncolors > 0 ? (Uint64)pal->ncolors * sizeof(SDL_Color) : 0 };
    return view;
}

static RustV_View matrix_view(const float *matrix)
{
    const RustV_View view = { (const Uint8 *)matrix, matrix ? 9 * sizeof(float) : 0 };
    return view;
}

static rv_SdlLight light(SDL_Surface *surface)
{
    const rv_SdlLight result = { SDL_COLORSPACETRANSFER(surface->colorspace),
                                SDL_GetSurfaceSDRWhitePoint(surface, surface->colorspace) };
    return result;
}

// SDL owns surface properties, color spaces, and the transform matrices.
// The RustV routines receive a snapshot valid for this single copy.
static rv_SdlTone tone_mapping(SDL_Surface *src, SDL_Surface *dst,
                               const float **to_wide, const float **to_dst)
{
    SDL_ColorPrimaries from = SDL_COLORSPACEPRIMARIES(src->colorspace);
    const SDL_ColorPrimaries to = SDL_COLORSPACEPRIMARIES(dst->colorspace);
    rv_SdlTone tone = { 0, 1.0f, SDL_GetSurfaceHDRHeadroom(src, src->colorspace),
                        SDL_GetSurfaceHDRHeadroom(dst, dst->colorspace) };
    if (tone.p_target == 0.0f) {
        tone.p_target = tone.p_source;
        SDL_SetFloatProperty(SDL_GetSurfaceProperties(dst), SDL_PROP_SURFACE_HDR_HEADROOM_FLOAT, tone.p_target);
    }
    if (tone.p_source > tone.p_target) {
        const char *name = SDL_GetStringProperty(SDL_GetSurfaceProperties(src), SDL_PROP_SURFACE_TONEMAP_OPERATOR_STRING, NULL);
        if (!name || SDL_strcasecmp(name, "chrome") == 0) {
            tone.p_method = 2;
            *to_wide = SDL_GetColorPrimariesConversionMatrix(from, SDL_COLOR_PRIMARIES_BT2020);
            if (*to_wide) {
                from = SDL_COLOR_PRIMARIES_BT2020;
            }
        } else if (SDL_strncmp(name, "*=", 2) == 0) {
            tone.p_method = 1;
            tone.p_scale = (float)SDL_atof(name + 2);
        }
    }
    if (from != to) {
        *to_dst = SDL_GetColorPrimariesConversionMatrix(from, to);
    }
    return tone;
}

static void blit(SDL_BlitInfo *info, bool floating)
{
    if (info->dst_h < 0 || info->dst_w < 0) {
        return;
    }
    if (info->src_w > 0 && info->src_h > 0 && info->dst_w && info->dst_h) {
        const rv_SdlRows from = rows(info->src_w, info->src_h, info->src_pitch);
        const rv_SdlRows to = rows(info->dst_w, info->dst_h, info->dst_pitch);
        const Uint8 *src = info->src + (from.p_bottom_up ? (ptrdiff_t)(info->src_h - 1) * info->src_pitch : 0);
        Uint8 *dst = info->dst + (to.p_bottom_up ? (ptrdiff_t)(info->dst_h - 1) * info->dst_pitch : 0);
        const RustV_View input = { src, span(from, info->src_fmt) };
        const RustV_Buffer output = { dst, span(to, info->dst_fmt) };
        const RustV_View sf = format_view(info->src_fmt), df = format_view(info->dst_fmt);
        const RustV_View sp = palette_view(info->src_pal), dp = palette_view(info->dst_pal);
        const Uint32 tint = ((Uint32)info->r << 24) | (info->g << 16) | (info->b << 8) | info->a;
        const rv_SdlCopy op = { (Uint32)info->flags, tint, info->colorkey };
        Uint64 scratch[256];
        const RustV_Buffer cache = { (Uint8 *)scratch, sizeof(scratch) };
        if (info->dst_fmt->format == SDL_PIXELFORMAT_INDEX8) {
            // Seed SDL's surface map exactly as the reference does. Some
            // indexed-to-indexed copies have no map, which is observable
            // through SDL_GetError even when the copy succeeds.
            (void)SDL_LookupRGBAColor(info->palette_map, 0, info->dst_pal);
        }
        if (floating) {
            const float *wide = NULL, *target = NULL;
            const rv_SdlLight a = light(info->src_surface), b = light(info->dst_surface);
            const rv_SdlTone tone = tone_mapping(info->src_surface, info->dst_surface, &wide, &target);
            rv_sdl_blit_float(input, from, sf, sp, output, to, df, dp, op, cache,
                              a, b, tone, matrix_view(wide), matrix_view(target));
        } else {
            rv_sdl_blit_pixels(input, from, sf, sp, output, to, df, dp, op, cache);
        }
    }

    // The SDL loop consumes dst and tests dst_h with post-decrement.
    if (info->dst_h) {
        info->dst += (ptrdiff_t)info->dst_h * info->dst_pitch;
    }
    info->dst_h = -1;
}

void SDL_Blit_Slow(SDL_BlitInfo *info)
{
    blit(info, false);
}

void SDL_Blit_Slow_Float(SDL_BlitInfo *info)
{
    blit(info, true);
}

#if defined(SDL_HAVE_BLIT_0) || defined(SDL_HAVE_BLIT_1)
SDL_COMPILE_TIME_ASSERT(rv_indexed, SDL_COPY_RLE_MASK == 0x7000 && SDL_COPY_BLEND == 16);

static void indexed(SDL_BlitInfo *info)
{
    if (info->dst_w <= 0 || info->dst_h <= 0 ||
        info->dst_w != info->src_w || info->dst_h != info->src_h) {
        return;
    }
    const int bits = info->src_fmt->bits_per_pixel;
    const int leading = bits == 8 ? 0 : info->leading_skip;
    const int bytes = info->dst_fmt->bytes_per_pixel;
    if (bits < 1 || bits > 8 || leading < 0 || leading >= 8 / bits || bytes < 1 || bytes > 4) {
        return;
    }
    const rv_SdlRows from = rows(info->src_w, info->src_h, info->src_pitch);
    const rv_SdlRows to = rows(info->dst_w, info->dst_h, info->dst_pitch);
    const Uint8 *src = info->src + (from.p_bottom_up ? (ptrdiff_t)(info->src_h - 1) * info->src_pitch : 0);
    Uint8 *dst = info->dst + (to.p_bottom_up ? (ptrdiff_t)(info->dst_h - 1) * info->dst_pitch : 0);
    const Uint64 row = ((from.p_plane.p_width + leading) * bits + 7) / 8;
    const RustV_View input = { src, (from.p_plane.p_height - 1) * from.p_plane.p_pitch + row };
    const RustV_Buffer output = { dst, span(to, info->dst_fmt) };
    const RustV_View map = { info->table, info->table ? (Uint64)256 * (bytes == 3 ? 4 : bytes) : 0 };
    const rv_SdlBitmap bitmap = { (Uint64)bits, SDL_PIXELORDER(info->src_fmt->format) == SDL_BITMAPORDER_4321,
                                  (Uint64)leading };
    const rv_SdlCopy op = { (Uint32)info->flags, info->a, info->colorkey };
    rv_sdl_blit_indexed(input, from, bitmap, palette_view(info->src_pal), map,
                        output, to, format_view(info->dst_fmt), op);
}

static SDL_BlitFunc choose_indexed(SDL_Surface *surface, bool bitmap)
{
    const SDL_BlitInfo *info = &surface->map.info;
    const int bits = SDL_BITSPERPIXEL(surface->format);
    const int bytes = SDL_BYTESPERPIXEL(info->dst_fmt->format);
    if (!SDL_ISPIXELFORMAT_INDEXED(surface->format) || (bits < 8) != bitmap) {
        return NULL;
    }
    return rv_sdl_index_mode(bits, bytes, (Uint32)info->flags, info->a) ? indexed : NULL;
}

#ifdef SDL_HAVE_BLIT_0
SDL_BlitFunc SDL_CalculateBlit0(SDL_Surface *surface)
{
    return choose_indexed(surface, true);
}
#endif

#ifdef SDL_HAVE_BLIT_1
SDL_BlitFunc SDL_CalculateBlit1(SDL_Surface *surface)
{
    return choose_indexed(surface, false);
}
#endif
#endif

#if defined(SDL_HAVE_BLIT_N) || defined(SDL_HAVE_BLIT_A)
// The packed copy path uses SDL's CPU policy to choose how to populate
// unused bytes in a 32-bit destination. All conversion runs in RustV.
static bool packed_simd(void)
{
#if defined(SDL_AVX2_INTRINSICS)
    if (SDL_HasAVX2()) return true;
#endif
#if defined(SDL_SSE4_1_INTRINSICS)
    if (SDL_HasSSE41()) return true;
#endif
#if defined(SDL_NEON_INTRINSICS) && (__ARM_ARCH >= 8) && (defined(__aarch64__) || defined(_M_ARM64))
    return true;
#else
    return false;
#endif
}

// Packed, unscaled transfers share one checked rectangle at the boundary.
static void transfer(SDL_BlitInfo *info, bool blend)
{
    if (info->src_w <= 0 || info->src_h <= 0 ||
        info->dst_w != info->src_w || info->dst_h != info->src_h) {
        return;
    }
    const rv_SdlRows from = rows(info->src_w, info->src_h, info->src_pitch);
    const rv_SdlRows to = rows(info->dst_w, info->dst_h, info->dst_pitch);
    const Uint8 *src = info->src + (from.p_bottom_up ? (ptrdiff_t)(info->src_h - 1) * info->src_pitch : 0);
    Uint8 *dst = info->dst + (to.p_bottom_up ? (ptrdiff_t)(info->dst_h - 1) * info->dst_pitch : 0);
    const RustV_View input = { src, span(from, info->src_fmt) };
    const RustV_Buffer output = { dst, span(to, info->dst_fmt) };
    const rv_SdlCopy op = { (Uint32)info->flags, info->a, info->colorkey };
    const RustV_View sf = format_view(info->src_fmt), df = format_view(info->dst_fmt);
    if (blend) {
        bool sse2 = false;
#ifdef SDL_SSE2_INTRINSICS
        sse2 = SDL_HasSSE2();
#endif
        const RustV_View map = { info->table, info->table && info->dst_pal ? 256 : 0 };
        rv_sdl_blit_alpha(input, from, sf, output, to, df, palette_view(info->dst_pal), map, op, sse2);
    } else {
        rv_sdl_blit_packed(input, from, sf, output, to, df, op, packed_simd());
    }
}

#ifdef SDL_HAVE_BLIT_A
static void alpha(SDL_BlitInfo *info)
{
    transfer(info, true);
}

SDL_BlitFunc SDL_CalculateBlitA(SDL_Surface *surface)
{
    return rv_sdl_alpha_mode((Uint32)surface->map.info.flags, surface->fmt->Amask != 0) ? alpha : NULL;
}
#endif

#ifdef SDL_HAVE_BLIT_N
static void packed(SDL_BlitInfo *info)
{
    transfer(info, false);
}

SDL_BlitFunc SDL_CalculateBlitN(SDL_Surface *surface)
{
    const SDL_BlitInfo *info = &surface->map.info;
    return rv_sdl_packed_mode(info->dst_fmt->bits_per_pixel, (Uint32)info->flags) ? packed : NULL;
}
#endif
#endif

#ifdef SDL_HAVE_BLIT_AUTO
static void generated(SDL_BlitInfo *info)
{
    if (info->src_w <= 0 || info->src_h <= 0 || info->dst_w <= 0 || info->dst_h <= 0) {
        return;
    }
    const rv_SdlRows from = rows(info->src_w, info->src_h, info->src_pitch);
    const rv_SdlRows to = rows(info->dst_w, info->dst_h, info->dst_pitch);
    const Uint8 *src = info->src + (from.p_bottom_up ? (ptrdiff_t)(info->src_h - 1) * info->src_pitch : 0);
    Uint8 *dst = info->dst + (to.p_bottom_up ? (ptrdiff_t)(info->dst_h - 1) * info->dst_pitch : 0);
    const RustV_View input = { src, span(from, info->src_fmt) };
    const RustV_Buffer output = { dst, span(to, info->dst_fmt) };
    const Uint32 tint = ((Uint32)info->r << 24) | (info->g << 16) | (info->b << 8) | info->a;
    const rv_SdlCopy op = { (Uint32)info->flags, tint, info->colorkey };
    const SDL_PixelFormat sf = info->src_fmt->format, df = info->dst_fmt->format;
    rv_sdl_blit_generated(input, from, sf, output, to, df, op);
    // Every generated function consumes the output. Only an unscaled
    // entry advances the input. SDL resets the spans before reuse.
    if (!(rv_sdl_generated_mode(sf, df, op.p_flags) & 1)) {
        info->src += (ptrdiff_t)info->dst_h * info->src_pitch;
    }
    info->dst += (ptrdiff_t)info->dst_h * info->dst_pitch;
    info->dst_h = -1;
}
#endif

// SDL retains the surface lifetime, locks and function pointer. RustV
// calculates the address offsets and sub-byte position of each crop.
static bool SDLCALL soft_transfer(SDL_Surface *src, const SDL_Rect *crop,
                                  SDL_Surface *dst, const SDL_Rect *area)
{
    bool read_lock = false, write_lock = false, ok = true;
    if (SDL_MUSTLOCK(dst)) {
        write_lock = SDL_LockSurface(dst);
        ok = write_lock;
    }
    if (SDL_MUSTLOCK(src)) {
        read_lock = SDL_LockSurface(src);
        ok = ok && read_lock;
    }
    if (ok) {
        SDL_BlitInfo *info = &src->map.info;
        const rv_SdlBlitOrigin from = origin(src, crop, info->src_fmt);
        const rv_SdlBlitOrigin to = origin(dst, area, info->dst_fmt);
        if (!from.p_valid || !to.p_valid) {
            ok = SDL_SetError("Invalid blit rectangle or pitch");
        } else if (crop->w && crop->h && area->w && area->h) {
            info->src = (Uint8 *)src->pixels + from.p_offset;
            info->src_w = crop->w;
            info->src_h = crop->h;
            info->src_pitch = src->pitch;
            info->src_skip = (int)from.p_skip;
            info->leading_skip = (int)from.p_leading;
            info->dst = (Uint8 *)dst->pixels + to.p_offset;
            info->dst_w = area->w;
            info->dst_h = area->h;
            info->dst_pitch = dst->pitch;
            info->dst_skip = (int)to.p_skip;
            ((SDL_BlitFunc)src->map.data)(info);
        }
    }
    if (write_lock) SDL_UnlockSurface(dst);
    if (read_lock) SDL_UnlockSurface(src);
    return ok;
}

static unsigned available_paths(void)
{
    unsigned paths = 0;
#ifdef SDL_HAVE_BLIT_0
    paths |= 1;
#endif
#ifdef SDL_HAVE_BLIT_1
    paths |= 2;
#endif
#ifdef SDL_HAVE_BLIT_A
    paths |= 4;
#endif
#ifdef SDL_HAVE_BLIT_N
    paths |= 8;
#endif
#ifdef SDL_HAVE_BLIT_AUTO
    paths |= 16;
#endif
    return paths;
}

static SDL_BlitFunc transfer_function(Uint64 route)
{
    switch (route) {
    case 1: return SDL_Blit_Slow_Float;
    case 2: return SDL_BlitCopy;
    case 3: return SDL_Blit_Slow;
#if defined(SDL_HAVE_BLIT_0) || defined(SDL_HAVE_BLIT_1)
    case 4: return indexed;
#endif
#ifdef SDL_HAVE_BLIT_A
    case 5: return alpha;
#endif
#ifdef SDL_HAVE_BLIT_N
    case 6: return packed;
#endif
#ifdef SDL_HAVE_BLIT_AUTO
    case 7: return generated;
#endif
    default: return NULL;
    }
}

bool SDL_CalculateBlit(SDL_Surface *surface, SDL_Surface *dst)
{
    SDL_BlitMap *map = &surface->map;
    SDL_BlitInfo *info = &map->info;
    const rv_SdlTransfer job = {
        surface->format, dst->format, map->identity != 0, surface->colorspace == dst->colorspace,
        surface->palette != NULL, dst->palette != NULL, surface->fmt->Amask != 0, available_paths()
    };
    const Uint64 route = rv_sdl_blit_route(job, (Uint32)info->flags, info->a);
    if (route != 0) {
        SDL_assert(!(surface->internal_flags & SDL_INTERNAL_SURFACE_RLEACCEL));
        map->blit = soft_transfer;
        info->src_surface = surface;
        info->src_fmt = surface->fmt;
        info->src_pal = surface->palette;
        info->dst_surface = dst;
        info->dst_fmt = dst->fmt;
        info->dst_pal = dst->palette;
#ifdef SDL_HAVE_RLE
        if ((info->flags & SDL_COPY_RLE_DESIRED) && SDL_RLESurface(surface)) {
            return true;
        }
#endif
        map->data = (void *)transfer_function(route);
        if (map->data) return true;
    }
    SDL_InvalidateMap(map);
    return SDL_SetError("Blit combination not supported");
}
