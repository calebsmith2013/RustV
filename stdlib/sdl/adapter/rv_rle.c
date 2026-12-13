// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "video/SDL_pixels_c.h"
#include "video/SDL_RLEaccel_c.h"
#include "rustv_sdl.h"
#include "rv_transfer.h"

#ifdef SDL_HAVE_RLE

// The bytes following this header are private to RustV. They are never
// used as a wire format. Locking the SDL surface restores its pixels.
typedef struct
{
    Uint64 size;
    Uint64 mode;
} RustV_RleCache;

static bool SDLCALL draw_cache(SDL_Surface *src, const SDL_Rect *crop,
                                SDL_Surface *dst, const SDL_Rect *area)
{
    if (!area->w || !area->h) return true;
    const bool lock = SDL_MUSTLOCK(dst);
    if (lock && !SDL_LockSurface(dst)) return false;
    const RustV_RleCache *cache = src->map.data;
    const rv_SdlBlitOrigin start = origin(dst, area, dst->fmt);
    bool ok = false;
    if (cache && start.p_valid && dst->pixels) {
        const rv_SdlRows to = rows(area->w, area->h, dst->pitch);
        const rv_SdlRect clip = { crop->x, crop->y, crop->w, crop->h };
        const RustV_View runs = { (const Uint8 *)(cache + 1), cache->size };
        Uint8 *base = (Uint8 *)dst->pixels + start.p_offset;
        if (to.p_bottom_up) base += (ptrdiff_t)(area->h - 1) * dst->pitch;
        const RustV_Buffer out = { base, span(to, dst->fmt) };
        ok = rv_sdl_rle_draw(runs, src->w, src->h, cache->mode, clip, out, to,
                             format_view(dst->fmt), src->map.info.a);
    }
    if (lock) SDL_UnlockSurface(dst);
    if (!ok) return SDL_SetError("Invalid compressed surface or blit area");
    return true;
}

bool SDL_RLESurface(SDL_Surface *surface)
{
    if (surface->internal_flags & SDL_INTERNAL_SURFACE_RLEACCEL) SDL_UnRLESurface(surface);
    SDL_BlitMap *map = &surface->map;
    SDL_Surface *target = map->info.dst_surface;
    // A lock on the destination would drop the cache of a self-copy.
    if (!target || target == surface || !surface->pixels || surface->w <= 0 || surface->h <= 0) {
        return false;
    }
    const RustV_View sf = format_view(surface->fmt), df = format_view(target->fmt);
    const rv_SdlCopy op = { (Uint32)map->info.flags, map->info.a, map->info.colorkey };
    const bool identity = map->identity != 0;
    const Uint64 mode = rv_sdl_rle_mode(sf, df, op.p_flags, identity);
    if (!mode) return false;

    const rv_SdlRows from = rows(surface->w, surface->h, surface->pitch);
    const Uint8 *base = surface->pixels;
    if (from.p_bottom_up) base += (ptrdiff_t)(surface->h - 1) * surface->pitch;
    const RustV_View pixels = { base, span(from, surface->fmt) };
    const RustV_Buffer empty = { NULL, 0 };
    const Uint64 size = rv_sdl_rle_encode(pixels, from, sf, df, op, identity, empty);
    if (!size || size > SIZE_MAX - sizeof(RustV_RleCache)) return false;
    RustV_RleCache *cache = SDL_malloc(sizeof(*cache) + (size_t)size);
    if (!cache) return false;
    cache->size = size;
    cache->mode = mode;
    const RustV_Buffer bytes = { (Uint8 *)(cache + 1), size };
    if (rv_sdl_rle_encode(pixels, from, sf, df, op, identity, bytes) != size) {
        SDL_free(cache);
        return false;
    }

    map->data = cache;
    map->blit = draw_cache;
    map->info.flags |= mode == 1 ? SDL_COPY_RLE_COLORKEY : SDL_COPY_RLE_ALPHAKEY;
    if (!(surface->flags & SDL_SURFACE_PREALLOCATED)) {
        surface->saved_pixels = surface->pixels;
        surface->pixels = NULL;
    }
    surface->internal_flags |= SDL_INTERNAL_SURFACE_RLEACCEL;
    SDL_UpdateSurfaceLockFlag(surface);
    return true;
}

void SDL_UnRLESurface(SDL_Surface *surface)
{
    if (!(surface->internal_flags & SDL_INTERNAL_SURFACE_RLEACCEL)) return;
    surface->internal_flags &= ~SDL_INTERNAL_SURFACE_RLEACCEL;
    surface->map.info.flags &= ~(SDL_COPY_RLE_COLORKEY | SDL_COPY_RLE_ALPHAKEY);
    if (!(surface->flags & SDL_SURFACE_PREALLOCATED)) {
        surface->pixels = surface->saved_pixels;
        surface->saved_pixels = NULL;
    }
    SDL_free(surface->map.data);
    surface->map.data = NULL;
    SDL_InvalidateMap(&surface->map);
    SDL_UpdateSurfaceLockFlag(surface);
}

#endif
