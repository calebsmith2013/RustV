// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "rustv_sdl.h"
#include "rv_scale.h"

static rv_SdlPlane dimensions(const SDL_Surface *s)
{
    const rv_SdlPlane p = { (Uint64)s->w, (Uint64)s->h, (Uint64)s->pitch };
    return p;
}

static rv_SdlRect region(const SDL_Surface *s, const SDL_Rect *r)
{
    const rv_SdlRect result = { r ? r->x : 0, r ? r->y : 0, r ? r->w : s->w, r ? r->h : s->h };
    return result;
}

static bool stretch_video(SDL_Surface *src, const SDL_Rect *crop, SDL_Surface *dst,
                          const SDL_Rect *area, SDL_ScaleMode mode)
{
    // Convert the destination only for a partial draw. Samples on the crop
    // edge can share chroma with a neighbor outside the drawn rectangle.
    const bool partial = area && (area->w != dst->w || area->h != dst->h);
    const rv_SdlVideoLayout from = rv_sdl_video_layout(src->format, dimensions(src));
    const rv_SdlVideoLayout to = rv_sdl_video_layout(dst->format, dimensions(dst));
    if (!from.p_kind || !to.p_kind || !src->pixels || !dst->pixels ||
        src->pitch <= 0 || dst->pitch <= 0 || from.p_length > SDL_MAX_SINT32 || to.p_length > SDL_MAX_SINT32) {
        return SDL_SetError("Invalid video surface storage");
    }
    SDL_Surface *image = SDL_ConvertSurface(src, SDL_PIXELFORMAT_XRGB8888);
    if (!image) return false;
    SDL_Surface *canvas = partial ? SDL_ConvertSurface(dst, SDL_PIXELFORMAT_XRGB8888)
                                  : SDL_CreateSurface(dst->w, dst->h, SDL_PIXELFORMAT_XRGB8888);
    SDL_Surface *frame = NULL;
    bool ok = canvas && SDL_StretchSurface(image, crop, canvas, area, mode);
    if (ok && partial) {
        frame = SDL_CreateSurface(dst->w, dst->h, dst->format);
        ok = frame != NULL;
    }
    if (ok) {
        SDL_Surface *target = partial ? frame : dst;
        ok = SDL_ConvertPixelsAndColorspace(dst->w, dst->h,
                                           canvas->format, SDL_COLORSPACE_SRGB, 0, canvas->pixels, canvas->pitch,
                                           dst->format, dst->colorspace, SDL_GetSurfaceProperties(dst),
                                           target->pixels, target->pitch);
    }
    if (ok && partial) {
        const rv_SdlVideoLayout storage = rv_sdl_video_layout(frame->format, dimensions(frame));
        const RustV_View input = { frame->pixels, storage.p_length };
        const RustV_Buffer output = { dst->pixels, to.p_length };
        if (!rv_sdl_video_patch(dst->format, input, dimensions(frame), output, dimensions(dst), region(dst, area))) {
            ok = SDL_SetError("Invalid video surface crop");
        }
    }
    SDL_DestroySurface(frame);
    SDL_DestroySurface(canvas);
    SDL_DestroySurface(image);
    return ok;
}

bool SDLCALL SDL_StretchSurface(SDL_Surface *src, const SDL_Rect *srcrect, SDL_Surface *dst,
                               const SDL_Rect *dstrect, SDL_ScaleMode mode)
{
    CHECK_PARAM(!SDL_SurfaceValid(src)) {
        return SDL_InvalidParamError("src");
    }
    CHECK_PARAM(!SDL_SurfaceValid(dst)) {
        return SDL_InvalidParamError("dst");
    }
    const rv_SdlRect crop = region(src, srcrect);
    const rv_SdlRect area = region(dst, dstrect);
    const Uint64 route = rv_sdl_stretch_route(dimensions(src), crop, src->format,
                                               dimensions(dst), area, dst->format, (Uint32)mode);
    switch (route) {
    case 0: return true;
    case 1: case 2: break;
    case 3: {
        SDL_Surface *converted = SDL_ConvertSurfaceAndColorspace(src, dst->format, dst->palette,
                                                                  dst->colorspace, dst->props);
        if (!converted) return false;
        const bool ok = SDL_StretchSurface(converted, srcrect, dst, dstrect, mode);
        SDL_DestroySurface(converted);
        return ok;
    }
    case 4: return stretch_video(src, srcrect, dst, dstrect, mode);
    case 5: return SDL_InvalidParamError("scaleMode");
    case 6: return SDL_SetError("Wrong format");
    case 7: return SDL_SetError("Invalid source blit rectangle");
    case 8: return SDL_SetError("Invalid destination blit rectangle");
    default: return SDL_SetError("Size too large for scaling");
    }

    const bool lock_dst = SDL_MUSTLOCK(dst);
    const bool lock_src = src != dst && SDL_MUSTLOCK(src);
    if (lock_dst && !SDL_LockSurface(dst)) return SDL_SetError("Unable to lock destination surface");
    if (lock_src && !SDL_LockSurface(src)) {
        if (lock_dst) SDL_UnlockSurface(dst);
        return SDL_SetError("Unable to lock source surface");
    }
    const bool ok = RustV_Stretch(src, dimensions(src), crop, dst, dimensions(dst), area, route == 2);
    if (lock_src) SDL_UnlockSurface(src);
    if (lock_dst) SDL_UnlockSurface(dst);
    return ok;
}
