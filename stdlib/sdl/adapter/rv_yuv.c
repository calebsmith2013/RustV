// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "video/SDL_yuv_c.h"
#include "rustv_sdl.h"

bool SDL_CalculateYUVSize(SDL_PixelFormat format, int w, int h, size_t *size, size_t *pitch)
{
#ifdef SDL_HAVE_YUV
    const rv_SdlPlane p = { (Uint64)w, (Uint64)h, 0 };
    const rv_SdlVideoLayout layout = rv_sdl_video_layout(format, p);
    if (!layout.p_kind || layout.p_length > PTRDIFF_MAX) {
        return SDL_Unsupported();
    }
    if (size) *size = (size_t)layout.p_length;
    if (pitch) *pitch = (size_t)layout.p_pitch;
    return true;
#else
    return SDL_Unsupported();
#endif
}

#ifdef SDL_HAVE_YUV

// The SDL API supplies dimensions and pitches, but no buffer lengths.
// Validate both layouts before taking a snapshot or writing a pixel.
static bool video_storage(SDL_PixelFormat format, rv_SdlPlane p, Uint64 *length)
{
    const rv_SdlVideoLayout layout = rv_sdl_video_layout(format, p);
    if (!p.p_pitch || !layout.p_kind || layout.p_length > PTRDIFF_MAX) {
        return SDL_SetError("Invalid YUV storage for %s", SDL_GetPixelFormatName(format));
    }
    *length = layout.p_length;
    return true;
}

static bool video_snapshot(RustV_View *src, RustV_Buffer dst, void **copy)
{
    const uintptr_t a = (uintptr_t)src->data;
    const uintptr_t b = (uintptr_t)dst.data;
    if (a < b ? b - a < src->size : a - b < dst.size) {
        *copy = SDL_malloc((size_t)src->size);
        if (!*copy) return false;
        SDL_memcpy(*copy, src->data, (size_t)src->size);
        src->data = *copy;
    }
    return true;
}

bool SDL_ConvertPixels_YUV_to_YUV(int width, int height,
    SDL_PixelFormat src_format, SDL_Colorspace src_colorspace, SDL_PropertiesID src_properties, const void *src, int src_pitch,
    SDL_PixelFormat dst_format, SDL_Colorspace dst_colorspace, SDL_PropertiesID dst_properties, void *dst, int dst_pitch)
{
    const rv_SdlPlane from = { (Uint64)width, (Uint64)height, (Uint64)src_pitch };
    const rv_SdlPlane to = { (Uint64)width, (Uint64)height, (Uint64)dst_pitch };
    RustV_View input = { src, 0 };
    RustV_Buffer output = { dst, 0 };
    void *copy = NULL;
    if (src_colorspace != dst_colorspace) {
        return SDL_SetError("SDL_ConvertPixels_YUV_to_YUV: colorspace conversion not supported");
    }
    if (!video_storage(src_format, from, &input.size) || !video_storage(dst_format, to, &output.size)) {
        return false;
    }
    if (!width || !height || (src == dst && src_format == dst_format && src_pitch == dst_pitch)) {
        return true;
    }
    if (src == dst && ((rv_sdl_video_kind(src_format) == 3) != (rv_sdl_video_kind(dst_format) == 3) ||
                       (src_format == SDL_PIXELFORMAT_P010) != (dst_format == SDL_PIXELFORMAT_P010))) {
        return SDL_SetError("Can't change YUV plane types in-place");
    }
    if (!video_snapshot(&input, output, &copy)) return false;
    const bool ok = rv_sdl_video_convert(src_format, input, from, dst_format, output, to);
    SDL_free(copy);
    return ok || SDL_SetError("Invalid YUV conversion");
}

typedef struct VideoFormat
{
    SDL_PixelFormat format;
    SDL_Colorspace space;
    SDL_PropertiesID props;
    int pitch;
} VideoFormat;

// Other RGB formats go through SDL's regular RGB converter, with a
// ten-bit intermediate for P010. The intermediate also separates any
// aliased input and output before the second stage starts writing.
static bool video_colors(int width, int height, const void *src, void *dst,
                         VideoFormat video, VideoFormat rgb, bool encode)
{
    const rv_SdlPlane pixels = { (Uint64)width, (Uint64)height, (Uint64)video.pitch };
    Uint64 length = 0;
    if (!video_storage(video.format, pixels, &length)) return false;
    const SDL_PixelFormat bridge = (SDL_PixelFormat)rv_sdl_video_rgb(video.format, video.space, rgb.format, encode);
    if (!bridge) return SDL_SetError("Unsupported YUV colorspace");
    if (!width || !height) return true;
    size_t minimum;
    if (rgb.pitch <= 0 || !SDL_CalculateSurfaceSize(rgb.format, width, height, NULL, &minimum, true) ||
        !minimum || minimum > (size_t)rgb.pitch) {
        return SDL_SetError("Invalid RGB storage");
    }

    const bool direct = bridge == rgb.format;
    const bool deep = video.format == SDL_PIXELFORMAT_P010;
    const SDL_Colorspace intermediate = deep ? video.space : SDL_COLORSPACE_SRGB;
    const SDL_PropertiesID props = deep ? video.props : 0;
    if ((!direct && width > SDL_MAX_SINT32 / 4) || (Uint64)rgb.pitch * height > PTRDIFF_MAX) {
        return SDL_SetError("RGB surface too large");
    }
    const int pitch = direct ? rgb.pitch : width * 4;
    const Uint64 bytes = direct ? (Uint64)pitch * (height - 1) + minimum : (Uint64)pitch * height;
    if (bytes > PTRDIFF_MAX) return SDL_SetError("RGB surface too large");
    const rv_SdlPlane colors = { (Uint64)width, (Uint64)height, (Uint64)pitch };
    RustV_View input = { src, encode ? bytes : length };
    RustV_Buffer output = { dst, encode ? length : bytes };
    void *temporary = NULL;
    if (direct) {
        if (!video_snapshot(&input, output, &temporary)) return false;
    } else {
        temporary = SDL_malloc((size_t)bytes);
        if (!temporary) return false;
        if (encode) {
            if (!SDL_ConvertPixelsAndColorspace(width, height,
                    rgb.format, rgb.space, rgb.props, src, rgb.pitch,
                    bridge, intermediate, props, temporary, pitch)) {
                SDL_free(temporary);
                return false;
            }
            input.data = temporary;
        } else {
            output.data = temporary;
        }
    }
    bool ok = encode ? rv_sdl_video_encode(input, colors, video.format, video.space, output, pixels)
                     : rv_sdl_video_decode(video.format, video.space, input, pixels, bridge, output, colors);
    if (!ok) {
        SDL_SetError("Invalid YUV conversion");
    } else if (!direct && !encode) {
        ok = SDL_ConvertPixelsAndColorspace(width, height,
                bridge, intermediate, props, temporary, pitch,
                rgb.format, rgb.space, rgb.props, dst, rgb.pitch);
    }
    SDL_free(temporary);
    return ok;
}

bool SDL_ConvertPixels_RGB_to_YUV(int width, int height,
    SDL_PixelFormat src_format, SDL_Colorspace src_colorspace, SDL_PropertiesID src_properties, const void *src, int src_pitch,
    SDL_PixelFormat dst_format, SDL_Colorspace dst_colorspace, SDL_PropertiesID dst_properties, void *dst, int dst_pitch)
{
    const VideoFormat rgb = { src_format, src_colorspace, src_properties, src_pitch };
    const VideoFormat video = { dst_format, dst_colorspace, dst_properties, dst_pitch };
    return video_colors(width, height, src, dst, video, rgb, true);
}

bool SDL_ConvertPixels_YUV_to_RGB(int width, int height,
    SDL_PixelFormat src_format, SDL_Colorspace src_colorspace, SDL_PropertiesID src_properties, const void *src, int src_pitch,
    SDL_PixelFormat dst_format, SDL_Colorspace dst_colorspace, SDL_PropertiesID dst_properties, void *dst, int dst_pitch)
{
    const VideoFormat video = { src_format, src_colorspace, src_properties, src_pitch };
    const VideoFormat rgb = { dst_format, dst_colorspace, dst_properties, dst_pitch };
    return video_colors(width, height, src, dst, video, rgb, false);
}
#endif // SDL_HAVE_YUV
