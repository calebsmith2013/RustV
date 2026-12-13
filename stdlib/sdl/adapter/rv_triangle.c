// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#ifdef SDL_VIDEO_RENDER_SW

#include <limits.h>
#include "render/software/SDL_triangle.h"
#include "video/SDL_surface_c.h"
#include "rustv_sdl.h"

SDL_COMPILE_TIME_ASSERT(rv_copy_flags, SDL_COPY_BLEND == 16 && SDL_COPY_ADD == 64 &&
                        SDL_COPY_MOD == 256 && SDL_COPY_MUL == 512 && SDL_COPY_COLORKEY == 1024);

void trianglepoint_2_fixedpoint(SDL_Point *p)
{
    p->x = (int)((Uint32)p->x << 1);
    p->y = (int)((Uint32)p->y << 1);
}

static rv_SdlCorner corner(const SDL_Point *dst, const SDL_Point *src, SDL_Color c)
{
    const Uint32 rgba = ((Uint32)c.r << 24) | (c.g << 16) | (c.b << 8) | c.a;
    const rv_SdlCorner p = { dst->x, dst->y, src ? src->x : 0, src ? src->y : 0, rgba };
    return p;
}

static RustV_View details(const SDL_Surface *s)
{
    const RustV_View v = { (const Uint8 *)s->fmt, sizeof(*s->fmt) };
    return v;
}

static RustV_View colors(const SDL_Surface *s)
{
    const SDL_Palette *p = s->palette;
    const RustV_View v = { p ? (const Uint8 *)p->colors : NULL, p ? (Uint64)p->ncolors * sizeof(SDL_Color) : 0 };
    return v;
}

static SDL_Rect bounds(rv_SdlRect r)
{
    const SDL_Rect box = { (int)r.p_x, (int)r.p_y, (int)r.p_w, (int)r.p_h };
    return box;
}

// The buffer starts at the first clipped column. Its final row ends at the
// last visible byte, never in the next row or beyond the allocation.
static RustV_Buffer region(SDL_Surface *s, int x, int y, int w, int h)
{
    const int bytes = s->fmt->bytes_per_pixel;
    const RustV_Buffer out = {
        (Uint8 *)s->pixels + (size_t)y * s->pitch + (size_t)x * bytes,
        (Uint64)(h - 1) * s->pitch + (Uint64)w * bytes
    };
    return out;
}

bool SDL_SW_FillTriangle(SDL_Surface *dst, SDL_Point *d0, SDL_Point *d1, SDL_Point *d2,
                         SDL_BlendMode blend, SDL_Color c0, SDL_Color c1, SDL_Color c2)
{
    if (!SDL_SurfaceValid(dst)) {
        return false;
    }
    const rv_SdlFace t = { corner(d0, NULL, c0), corner(d1, NULL, c1), corner(d2, NULL, c2) };
    const rv_SdlFaceBounds shape = rv_sdl_triangle_bounds(t);
    if (!shape.p_area) {
        return true;
    }
    const bool locked = SDL_MUSTLOCK(dst);
    if (locked && !SDL_LockSurface(dst)) {
        return false;
    }
    SDL_Surface *tmp = NULL;
    bool result = true;
    SDL_Rect r = bounds(shape.p_box);
    SDL_Rect clip = { 0, 0, dst->w, dst->h };
    SDL_GetRectIntersection(&r, &clip, &r);
    SDL_GetSurfaceClipRect(dst, &clip);
    SDL_GetRectIntersection(&r, &clip, &r);

    // SDL owns format selection, lifetime and compositing the intermediate.
    if (blend != SDL_BLENDMODE_NONE) {
        const SDL_PixelFormat type = SDL_ISPIXELFORMAT_ALPHA(dst->format) ? dst->format : SDL_PIXELFORMAT_ARGB8888;
        tmp = SDL_CreateSurface(r.w, r.h, type);
        if (!tmp) {
            result = false;
            goto end;
        }
        if (blend == SDL_BLENDMODE_MOD) {
            SDL_FillSurfaceRect(tmp, NULL, SDL_MapSurfaceRGBA(tmp, 255, 255, 255, 255));
        }
        SDL_SetSurfaceBlendMode(tmp, blend);
    }
    SDL_Surface *out = tmp ? tmp : dst;
    if (!SDL_RectEmpty(&r) && out->fmt->bytes_per_pixel <= 4) {
        const rv_SdlPlane to = { r.w, r.h, out->pitch };
        const RustV_Buffer pixels = region(out, tmp ? 0 : r.x, tmp ? 0 : r.y, r.w, r.h);
        const rv_SdlEdges e = rv_sdl_triangle_edges(t, shape.p_area, r.x, r.y);
        if (!rv_sdl_fill_triangle(pixels, to, details(out), colors(out), t, e)) {
            result = SDL_SetError("Invalid triangle surface");
        }
    }
    if (tmp) {
        SDL_BlitSurface(tmp, NULL, dst, &r);
        SDL_DestroySurface(tmp);
    }
end:
    if (locked) {
        SDL_UnlockSurface(dst);
    }
    return result;
}

static bool fits_product(int value, Sint64 area)
{
    return value >= INT_MIN / area && value <= INT_MAX / area;
}

static bool checked(Sint64 n, const char *name)
{
    return (n >= INT_MIN && n <= INT_MAX) || SDL_SetError("integer overflow (%s = %" SDL_PRIs64 ")", name, n);
}

bool SDL_SW_BlitTriangle(SDL_Surface *src, SDL_Point *s0, SDL_Point *s1, SDL_Point *s2,
                         SDL_Surface *dst, SDL_Point *d0, SDL_Point *d1, SDL_Point *d2,
                         SDL_Color c0, SDL_Color c1, SDL_Color c2,
                         SDL_TextureAddressMode u, SDL_TextureAddressMode v)
{
    CHECK_PARAM(!SDL_SurfaceValid(src)) {
        return SDL_InvalidParamError("src");
    }
    CHECK_PARAM(!SDL_SurfaceValid(dst)) {
        return SDL_InvalidParamError("dst");
    }
    const rv_SdlFace t = { corner(d0, s0, c0), corner(d1, s1, c1), corner(d2, s2, c2) };
    const rv_SdlFaceBounds shape = rv_sdl_triangle_bounds(t);
    if (!shape.p_area) {
        return true;
    }
    const bool dst_locked = SDL_MUSTLOCK(dst);
    if (dst_locked && !SDL_LockSurface(dst)) {
        return false;
    }
    bool result = true;
    const bool src_locked = SDL_MUSTLOCK(src);
    if (src_locked && !SDL_LockSurface(src)) {
        result = false;
        goto unlock_dst;
    }
    SDL_BlendMode blend;
    SDL_GetSurfaceBlendMode(src, &blend);
    SDL_Rect r = bounds(shape.p_box);
    SDL_Rect clip;
    SDL_GetSurfaceClipRect(dst, &clip);
    SDL_GetRectIntersection(&r, &clip, &r);
    const rv_SdlEdges e = rv_sdl_triangle_edges(t, shape.p_area, r.x, r.y);
    const bool white = (t.p_a.p_rgba & t.p_b.p_rgba & t.p_c.p_rgba) == SDL_MAX_UINT32;
    const bool direct = blend == SDL_BLENDMODE_NONE && src->format == dst->format && white;
    if (!fits_product(s2->x, e.p_area) || !fits_product(s2->y, e.p_area)) {
        result = SDL_SetError("triangle area overflow");
    } else if (!direct && (!checked(e.p_area, "area") || !checked(e.p_row.p_a, "w0_row") ||
                          !checked(e.p_row.p_b, "w1_row") || !checked(e.p_row.p_c, "w2_row"))) {
        result = false;
    } else if (!SDL_RectEmpty(&r) && src->fmt->bytes_per_pixel <= 4 && dst->fmt->bytes_per_pixel <= 4) {
        const rv_SdlTexture mode = {
            direct, u == SDL_TEXTURE_ADDRESS_WRAP, v == SDL_TEXTURE_ADDRESS_WRAP,
            src->format == SDL_PIXELFORMAT_ARGB2101010, dst->format == SDL_PIXELFORMAT_ARGB2101010,
            src->map.info.flags, src->map.info.colorkey
        };
        const rv_SdlPlane from = { src->w, src->h, src->pitch };
        const rv_SdlPlane to = { r.w, r.h, dst->pitch };
        const RustV_View input = {
            (const Uint8 *)src->pixels,
            src->h > 0 ? (Uint64)(src->h - 1) * src->pitch + (Uint64)src->w * src->fmt->bytes_per_pixel : 0
        };
        const RustV_Buffer output = region(dst, r.x, r.y, r.w, r.h);
        if (!rv_sdl_blit_triangle(input, from, details(src), colors(src), output, to, details(dst), mode, t, e)) {
            result = SDL_SetError("Invalid triangle surface");
        }
    }
    if (src_locked) {
        SDL_UnlockSurface(src);
    }
unlock_dst:
    if (dst_locked) {
        SDL_UnlockSurface(dst);
    }
    return result;
}

#endif
