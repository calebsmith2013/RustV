// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#ifdef SDL_VIDEO_RENDER_SW

#include "render/software/SDL_drawpoint.h"
#include "render/software/SDL_drawline.h"
#include "render/software/SDL_blendpoint.h"
#include "render/software/SDL_blendline.h"
#include "render/software/SDL_blendfillrect.h"
#include "video/SDL_surface_c.h"
#include "rustv_sdl.h"

SDL_COMPILE_TIME_ASSERT(rv_draw_modes, SDL_BLENDMODE_NONE == 0 && SDL_BLENDMODE_BLEND == 1 &&
                        SDL_BLENDMODE_ADD == 2 && SDL_BLENDMODE_MOD == 4 && SDL_BLENDMODE_MUL == 8 &&
                        SDL_BLENDMODE_BLEND_PREMULTIPLIED == 16 && SDL_BLENDMODE_ADD_PREMULTIPLIED == 32);

// SDL owns the surface, the format descriptor and the thread's error string.
// RustV owns pixel conversion, clipping, line stepping and compositing.
typedef enum { RV_POINTS, RV_LINE, RV_STRIP, RV_RECTS } DrawOp;

static rv_SdlInk packed(Uint32 color)
{
    const rv_SdlInk ink = { color, 0, true };
    return ink;
}

static rv_SdlInk blended(SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    const rv_SdlInk ink = { ((Uint32)r << 24) | ((Uint32)g << 16) | ((Uint32)b << 8) | a, mode, false };
    return ink;
}

static bool draw(SDL_Surface *dst, const char *name, DrawOp op, const void *items, int count, rv_SdlInk ink)
{
    if (!SDL_SurfaceValid(dst)) {
        if (op == RV_STRIP && !ink.p_packed) {
            return SDL_SetError("SDL_BlendLines(): Passed NULL destination surface");
        }
        return SDL_SetError("Parameter '%s(): dst' is invalid", name);
    }
    const int bytes = dst->fmt->bytes_per_pixel;
    const bool lines = op == RV_LINE || op == RV_STRIP;
    if (dst->fmt->bits_per_pixel < 8 ||
        (lines && bytes != 2 && bytes != 4 && !(ink.p_packed && bytes == 1))) {
        return SDL_SetError("%s(): Unsupported surface format", name);
    }
    if (count <= 0 || SDL_RectEmpty(&dst->clip_rect)) {
        return true;
    }
    if (!items || !dst->pixels || dst->pitch <= 0 || dst->w <= 0 || dst->h <= 0) {
        return SDL_SetError("%s(): Invalid surface or input storage", name);
    }
    // Packed point dispatch skips larger formats. A blended batch checks
    // support only once an element survives clipping.
    if (bytes > 4 && ink.p_packed) {
        return true;
    }
    const SDL_Rect r = dst->clip_rect;
    const rv_SdlRect clip = { r.x, r.y, r.w, r.h };
    const rv_SdlPlane plane = { (Uint64)dst->w, (Uint64)dst->h, (Uint64)dst->pitch };
    const RustV_View fmt = { (const Uint8 *)dst->fmt, sizeof(*dst->fmt) };
    const RustV_View input = { (const Uint8 *)items, (Uint64)count * (op == RV_RECTS ? sizeof(SDL_Rect) : sizeof(SDL_Point)) };
    const RustV_Buffer target = {
        (Uint8 *)dst->pixels, (Uint64)(dst->h - 1) * dst->pitch + (Uint64)dst->w * bytes
    };
    Uint64 result;
    if (lines) {
        result = rv_sdl_draw_lines(target, plane, fmt, clip, input, ink, op == RV_STRIP);
    } else if (op == RV_RECTS) {
        result = rv_sdl_blend_rects(target, plane, fmt, clip, input, ink);
    } else {
        result = rv_sdl_draw_points(target, plane, fmt, clip, input, ink);
    }
    switch (result) {
    case 0:
        return true;
    case 1:
        return SDL_Unsupported();
    case 3:
        SDL_Unsupported();
        return true;
    case 4:
        SDL_SetError("Potential rect math overflow");
        return true;
    default:
        return SDL_SetError("%s(): Invalid surface or input storage", name);
    }
}

bool SDL_DrawPoint(SDL_Surface *dst, int x, int y, Uint32 color)
{
    const SDL_Point point = { x, y };
    return draw(dst, "SDL_DrawPoint", RV_POINTS, &point, 1, packed(color));
}

bool SDL_DrawPoints(SDL_Surface *dst, const SDL_Point *points, int count, Uint32 color)
{
    return draw(dst, "SDL_DrawPoints", RV_POINTS, points, count, packed(color));
}

bool SDL_DrawLine(SDL_Surface *dst, int x1, int y1, int x2, int y2, Uint32 color)
{
    const SDL_Point pair[2] = { { x1, y1 }, { x2, y2 } };
    return draw(dst, "SDL_DrawLine", RV_LINE, pair, 2, packed(color));
}

bool SDL_DrawLines(SDL_Surface *dst, const SDL_Point *points, int count, Uint32 color)
{
    return draw(dst, "SDL_DrawLines", RV_STRIP, points, count, packed(color));
}

bool SDL_BlendPoint(SDL_Surface *dst, int x, int y, SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    const SDL_Point point = { x, y };
    return draw(dst, "SDL_BlendPoint", RV_POINTS, &point, 1, blended(mode, r, g, b, a));
}

bool SDL_BlendPoints(SDL_Surface *dst, const SDL_Point *points, int count, SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    return draw(dst, "SDL_BlendPoints", RV_POINTS, points, count, blended(mode, r, g, b, a));
}

bool SDL_BlendLine(SDL_Surface *dst, int x1, int y1, int x2, int y2, SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    const SDL_Point pair[2] = { { x1, y1 }, { x2, y2 } };
    return draw(dst, "SDL_BlendLine", RV_LINE, pair, 2, blended(mode, r, g, b, a));
}

bool SDL_BlendLines(SDL_Surface *dst, const SDL_Point *points, int count, SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    return draw(dst, "SDL_BlendLines", RV_STRIP, points, count, blended(mode, r, g, b, a));
}

bool SDL_BlendFillRect(SDL_Surface *dst, const SDL_Rect *rect, SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    if (!rect && SDL_SurfaceValid(dst)) {
        rect = &dst->clip_rect;
    }
    return draw(dst, "SDL_BlendFillRect", RV_RECTS, rect, 1, blended(mode, r, g, b, a));
}

bool SDL_BlendFillRects(SDL_Surface *dst, const SDL_Rect *rects, int count, SDL_BlendMode mode, Uint8 r, Uint8 g, Uint8 b, Uint8 a)
{
    return draw(dst, "SDL_BlendFillRects", RV_RECTS, rects, count, blended(mode, r, g, b, a));
}
#endif
