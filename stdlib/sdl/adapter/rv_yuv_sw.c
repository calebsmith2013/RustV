// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#ifdef SDL_HAVE_YUV

#include "render/SDL_yuv_sw_c.h"
#include "video/SDL_surface_c.h"
#include "rustv_sdl.h"

static rv_SdlPlane size_of_texture(const SDL_SW_YUVTexture *sw)
{
    const rv_SdlPlane size = { (Uint64)sw->w, (Uint64)sw->h, (Uint64)sw->pitches[0] };
    return size;
}

static rv_SdlRect texture_box(const SDL_SW_YUVTexture *sw, const SDL_Rect *rect)
{
    const rv_SdlRect box = { rect ? rect->x : 0, rect ? rect->y : 0,
                             rect ? rect->w : sw->w, rect ? rect->h : sw->h };
    return box;
}

SDL_SW_YUVTexture *SDL_SW_CreateYUVTexture(SDL_PixelFormat format, SDL_Colorspace space, int w, int h)
{
    const rv_SdlPlane size = { (Uint64)w, (Uint64)h, 0 };
    const rv_SdlVideoLayout layout = rv_sdl_video_layout(format, size);
    if (!layout.p_kind || !layout.p_length || layout.p_length > PTRDIFF_MAX) {
        SDL_SetError("Unsupported YUV format or dimensions");
        return NULL;
    }
    SDL_SW_YUVTexture *sw = (SDL_SW_YUVTexture *)SDL_calloc(1, sizeof(*sw));
    if (!sw) return NULL;
    sw->pixels = (Uint8 *)SDL_aligned_alloc(SDL_GetSIMDAlignment(), (size_t)layout.p_length);
    if (!sw->pixels) {
        SDL_free(sw);
        return NULL;
    }
    // A partial first upload must not convert uninitialized bytes.
    SDL_memset(sw->pixels, 0, (size_t)layout.p_length);
    sw->format = format;
    sw->colorspace = space;
    sw->w = w;
    sw->h = h;
    sw->planes[0] = sw->pixels;
    sw->pitches[0] = (int)layout.p_pitch;
    if (layout.p_kind != 3) {
        sw->planes[1] = sw->pixels + SDL_min(layout.p_u, layout.p_v);
        sw->pitches[1] = (int)layout.p_chroma;
        if (layout.p_kind == 1) {
            sw->planes[2] = sw->pixels + SDL_max(layout.p_u, layout.p_v);
            sw->pitches[2] = sw->pitches[1];
        }
    }
    return sw;
}

bool SDL_SW_QueryYUVTexturePixels(SDL_SW_YUVTexture *sw, void **pixels, int *pitch)
{
    *pixels = sw->pixels;
    *pitch = sw->pitches[0];
    return true;
}

// Only SDL knows the caller's pointer. RustV computes the minimum byte
// extent, including the offset of row zero for a plane with negative pitch.
static bool plane_view(const void *ptr, rv_SdlUploadPart part, RustV_View *view,
                       RustV_Buffer output, void **snapshot)
{
    if (!part.p_length) return true;
    if (!ptr || part.p_length > PTRDIFF_MAX || part.p_offset > PTRDIFF_MAX) {
        return SDL_SetError("Invalid YUV texture plane");
    }
    const uintptr_t addr = (uintptr_t)ptr;
    const uintptr_t offset = (uintptr_t)part.p_offset;
    const bool backwards = part.p_rows.p_bottom_up;
    if (backwards ? addr < offset : addr > UINTPTR_MAX - offset) {
        return SDL_SetError("Invalid YUV texture plane offset");
    }
    const uintptr_t start = backwards ? addr - offset : addr + offset;
    const uintptr_t dest = (uintptr_t)output.data;
    if (start > UINTPTR_MAX - part.p_length) {
        return SDL_SetError("Invalid YUV texture plane size");
    }
    view->size = part.p_length;
    view->data = (const void *)start;
    // The base of a contiguous input can belong to this allocation even
    // when its padded chroma offset has already passed the allocation end.
    if ((addr >= dest && addr - dest < output.size) ||
        (start < dest ? dest - start < view->size : start - dest < output.size)) {
        if (start < dest || start - dest >= output.size || view->size > output.size - (start - dest)) {
            return SDL_SetError("YUV input extends outside the texture");
        }
        *snapshot = SDL_malloc((size_t)view->size);
        if (!*snapshot) return false;
        SDL_memcpy(*snapshot, view->data, (size_t)view->size);
        view->data = *snapshot;
    }
    return true;
}

static bool upload(SDL_SW_YUVTexture *sw, const SDL_Rect *rect, int mode,
                   const void *y, int yp, const void *u, int up, const void *v, int vp)
{
    const rv_SdlPlane size = size_of_texture(sw);
    const rv_SdlRect box = texture_box(sw, rect);
    const rv_SdlUpload plan = rv_sdl_texture_plan(sw->format, size, box, mode, yp, up, vp);
    if (!plan.p_y.p_length) return SDL_SetError("Invalid YUV update rectangle, layout or pitch");
    const RustV_Buffer dst = { sw->pixels, rv_sdl_video_layout(sw->format, size).p_length };
    RustV_View src[3] = { { NULL, 0 } };
    void *copies[3] = { NULL, NULL, NULL };
    bool ok = plane_view(y, plan.p_y, &src[0], dst, &copies[0]) &&
              plane_view(u, plan.p_u, &src[1], dst, &copies[1]) &&
              plane_view(v, plan.p_v, &src[2], dst, &copies[2]);
    if (ok && !rv_sdl_texture_write(sw->format, dst, size, box, mode, src[0], yp, src[1], up, src[2], vp)) {
        ok = SDL_SetError("Invalid YUV texture storage");
    }
    for (int i = 0; i < 3; ++i) SDL_free(copies[i]);
    return ok;
}

bool SDL_SW_UpdateYUVTexture(SDL_SW_YUVTexture *sw, const SDL_Rect *rect, const void *pixels, int pitch)
{
    return upload(sw, rect, 0, pixels, pitch, pixels, 0, pixels, 0);
}

bool SDL_SW_UpdateYUVTexturePlanar(SDL_SW_YUVTexture *sw, const SDL_Rect *rect, const Uint8 *y,
                                   int yp, const Uint8 *u, int up, const Uint8 *v, int vp)
{
    return upload(sw, rect, 1, y, yp, u, up, v, vp);
}

bool SDL_SW_UpdateNVTexturePlanar(SDL_SW_YUVTexture *sw, const SDL_Rect *rect, const Uint8 *y,
                                  int yp, const Uint8 *uv, int uvp)
{
    return upload(sw, rect, 2, y, yp, uv, uvp, NULL, 0);
}

bool SDL_SW_LockYUVTexture(SDL_SW_YUVTexture *sw, const SDL_Rect *rect, void **pixels, int *pitch)
{
    if (rv_sdl_texture_route(size_of_texture(sw), texture_box(sw, rect), sw->w, sw->h) != 1) {
        return SDL_SetError("YUV textures only support full surface locks");
    }
    return SDL_SW_QueryYUVTexturePixels(sw, pixels, pitch);
}

void SDL_SW_UnlockYUVTexture(SDL_SW_YUVTexture *sw)
{
    (void)sw;
}

static bool decode(SDL_SW_YUVTexture *sw, SDL_PixelFormat format, void *pixels, int pitch)
{
    return SDL_ConvertPixelsAndColorspace(sw->w, sw->h, sw->format, sw->colorspace, 0,
        sw->pixels, sw->pitches[0], format, SDL_COLORSPACE_SRGB, 0, pixels, pitch);
}

bool SDL_SW_CopyYUVToRGB(SDL_SW_YUVTexture *sw, const SDL_Rect *rect, SDL_PixelFormat format,
                         int w, int h, void *pixels, int pitch)
{
    const Uint64 route = rv_sdl_texture_route(size_of_texture(sw), texture_box(sw, rect), w, h);
    if (!route || !pixels || pitch <= 0) return SDL_SetError("Invalid YUV copy");
    if (route == 1) return decode(sw, format, pixels, pitch);

    // Keep only owned scratch storage between calls. The caller's size,
    // pitch and pointer can all change, even with the same output format.
    if (sw->stretch && sw->target_format != format) {
        SDL_DestroySurface(sw->stretch);
        sw->stretch = NULL;
    }
    if (!sw->stretch) {
        sw->stretch = SDL_CreateSurface(sw->w, sw->h, format);
        if (!sw->stretch) return false;
        sw->target_format = format;
    }
    if (!decode(sw, format, sw->stretch->pixels, sw->stretch->pitch)) return false;
    SDL_Surface *display = SDL_CreateSurfaceFrom(w, h, format, pixels, pitch);
    if (!display) return false;
    const bool ok = SDL_StretchSurface(sw->stretch, rect, display, NULL, SDL_SCALEMODE_NEAREST);
    SDL_DestroySurface(display);
    return ok;
}

void SDL_SW_DestroyYUVTexture(SDL_SW_YUVTexture *sw)
{
    if (sw) {
        SDL_aligned_free(sw->pixels);
        SDL_DestroySurface(sw->stretch);
        SDL_free(sw);
    }
}
#endif // SDL_HAVE_YUV
