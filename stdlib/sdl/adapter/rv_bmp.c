// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "rustv_sdl.h"

static bool bitmap_error(Uint64 code)
{
    const RustV_View msg = rv_sdl_bmp_message(code);
    return SDL_SetError("%.*s", (int)msg.size, (const char *)msg.data);
}

static bool read_exact(SDL_IOStream *src, void *buf, size_t size)
{
    return SDL_ReadIO(src, buf, size) == size || bitmap_error(2);
}

bool SDL_IsBMP(SDL_IOStream *src)
{
    const Sint64 start = SDL_TellIO(src);
    if (start < 0) return false;
    Uint8 sig[2];
    const RustV_View bytes = { sig, SDL_ReadIO(src, sig, sizeof(sig)) };
    return SDL_SeekIO(src, start, SDL_IO_SEEK_SET) == start && rv_sdl_bmp_signature(bytes);
}

static bool read_header(SDL_IOStream *src, Sint64 start, rv_SdlBmp *file)
{
    Uint8 data[70];
    RustV_View header = { data, 0 };
    Uint64 want;
    while ((want = rv_sdl_bmp_need(header)) > header.size) {
        if (want > sizeof(data) || !read_exact(src, data + header.size, (size_t)(want - header.size))) {
            return false;
        }
        header.size = want;
    }
    *file = rv_sdl_bmp_open(header);
    if (file->p_error) return bitmap_error(file->p_error);

    // Check file-relative offsets and storage before creating the surface.
    const Uint64 size = file->p_pitch * file->p_height;
    const bool rle = file->p_compression == 1 || file->p_compression == 2;
    const Uint64 end = rv_sdl_bmp_required(*file);
    if (end > (Uint64)(SDL_MAX_SINT64 - start) || size > PTRDIFF_MAX) return bitmap_error(9);
    const Sint64 length = SDL_GetIOSize(src);
    if (length >= 0 && length < start + (Sint64)end) return bitmap_error(2);
    // Compressed images and streams with unknown size cannot prove the
    // allocation against actual file bytes. Bound those to 256 MiB.
    if ((rle || length < 0) && size > 256 * 1024 * 1024) return bitmap_error(9);
    if (length < 0) SDL_ClearError();
    return true;
}

static bool read_palette(SDL_IOStream *src, Sint64 start, SDL_Surface *surface, rv_SdlBmp file)
{
    Uint8 entries[256 * 4];
    const Sint64 at = start + (Sint64)file.p_palette;
    const RustV_View colors = { entries, file.p_colors * file.p_entry };
    SDL_Palette *palette = SDL_CreateSurfacePalette(surface);
    if (!palette) return false;
    if ((Uint64)palette->ncolors < file.p_colors || colors.size > sizeof(entries)) return bitmap_error(12);
    if (SDL_SeekIO(src, at, SDL_IO_SEEK_SET) != at || !read_exact(src, entries, (size_t)colors.size)) {
        return false;
    }
    const RustV_Buffer dst = { (Uint8 *)palette->colors, file.p_colors * sizeof(SDL_Color) };
    palette->ncolors = (int)file.p_colors;
    return rv_sdl_bmp_colors(colors, file.p_colors, file.p_entry, dst, true) || bitmap_error(12);
}

static bool read_rows(SDL_IOStream *src, SDL_Surface *surface, rv_SdlBmp file)
{
    const Uint64 pitch = (Uint64)surface->pitch;
    if (!surface->pixels || pitch < file.p_row || file.p_height * pitch > PTRDIFF_MAX) {
        return bitmap_error(12);
    }
    const RustV_Buffer pixels = { (Uint8 *)surface->pixels, pitch * file.p_height };
    if (file.p_compression == 1 || file.p_compression == 2) {
        rv_SdlBmpRun pos = { 0, 0, 0 };
        SDL_memset(pixels.data, 0, (size_t)pixels.size);
        while (!pos.p_status) {
            Uint8 data[258];
            RustV_View packet = { data, 2 };
            if (!read_exact(src, data, 2)) return false;
            packet.size = rv_sdl_bmp_packet(file.p_bits, packet);
            if (packet.size < 2 || packet.size > sizeof(data)) return bitmap_error(11);
            if (packet.size > 2 && !read_exact(src, data + 2, (size_t)packet.size - 2)) return false;
            pos = rv_sdl_bmp_run(file, pos, packet, pixels, pitch);
        }
        if (pos.p_status != 1) return bitmap_error(pos.p_status);
    } else {
        for (Uint64 y = 0; y < file.p_height; ++y) {
            const Uint64 row = rv_sdl_bmp_line(file.p_height, file.p_top, y);
            Uint8 *dst = pixels.data + pitch * row;
            if (pitch >= file.p_pitch) {
                if (!read_exact(src, dst, (size_t)file.p_pitch)) return false;
            } else {
                Uint8 pad[3];
                if (!read_exact(src, dst, (size_t)file.p_row) ||
                    !read_exact(src, pad, (size_t)(file.p_pitch - file.p_row))) return false;
            }
        }
    }
    const Uint64 status = rv_sdl_bmp_finish(file, pixels, pitch);
    return !status || bitmap_error(status);
}

SDL_Surface *SDL_LoadBMP_IO(SDL_IOStream *src, bool closeio)
{
    if (!src) {
        SDL_InvalidParamError("src");
        return NULL;
    }
    const Sint64 start = SDL_TellIO(src);
    rv_SdlBmp file;
    SDL_Surface *surface = NULL;
    if (start >= 0 && read_header(src, start, &file)) {
        const Sint64 at = start + (Sint64)file.p_pixels;
        surface = SDL_CreateSurface((int)file.p_width, (int)file.p_height, (SDL_PixelFormat)file.p_format);
        if (surface && ((file.p_colors && !read_palette(src, start, surface, file)) ||
                        SDL_SeekIO(src, at, SDL_IO_SEEK_SET) != at || !read_rows(src, surface, file))) {
            SDL_DestroySurface(surface);
            surface = NULL;
        }
    }
    if (!surface && start >= 0) SDL_SeekIO(src, start, SDL_IO_SEEK_SET);
    if (closeio) SDL_CloseIO(src);
    return surface;
}

SDL_Surface *SDL_LoadBMP(const char *file)
{
    SDL_IOStream *src = SDL_IOFromFile(file, "rb");
    return src ? SDL_LoadBMP_IO(src, true) : NULL;
}

static SDL_Surface *save_surface(SDL_Surface *src)
{
    if (!SDL_SurfaceValid(src)) {
        SDL_InvalidParamError("surface");
        return NULL;
    }
    const bool indexed = SDL_ISPIXELFORMAT_INDEXED(src->format);
    if (indexed && !src->palette) {
        SDL_SetError("Indexed BMP requires a palette");
        return NULL;
    }
    const bool alpha = SDL_BITSPERPIXEL(src->format) >= 8 &&
        (SDL_ISPIXELFORMAT_ALPHA(src->format) || (src->map.info.flags & SDL_COPY_COLORKEY));
    if (!alpha && indexed) return src;
    const SDL_PixelFormat format = alpha ? SDL_PIXELFORMAT_BGRA32 : SDL_PIXELFORMAT_BGR24;
    return src->format == format ? src : SDL_ConvertSurface(src, format);
}

static bool write_exact(SDL_IOStream *dst, const void *buf, size_t size)
{
    return SDL_WriteIO(dst, buf, size) == size || SDL_SetError("Short BMP write");
}

static bool write_rows(SDL_IOStream *dst, SDL_Surface *image, Uint8 *row,
                       const Uint8 *header, rv_SdlBmpSave plan, int bits, int count)
{
    if (!write_exact(dst, header, (size_t)plan.p_header)) return false;
    if (count) {
        Uint8 entries[256 * 4];
        const RustV_View colors = { (const Uint8 *)image->palette->colors, count * sizeof(SDL_Color) };
        const RustV_Buffer table = { entries, sizeof(entries) };
        if (!rv_sdl_bmp_colors(colors, count, 4, table, false)) return bitmap_error(12);
        if (!write_exact(dst, entries, (size_t)count * 4)) return false;
    }
    const bool low = SDL_PIXELORDER(image->format) == SDL_BITMAPORDER_4321;
    const RustV_Buffer out = { row, plan.p_pitch };
    for (int y = 0; y < image->h; ++y) {
        const Uint64 line = rv_sdl_bmp_line(image->h, false, y);
        const Uint8 *pixels = (const Uint8 *)image->pixels + line * image->pitch;
        const RustV_View src = { pixels, plan.p_row };
        if (!rv_sdl_bmp_write_row(image->w, bits, count, low, src, out)) return bitmap_error(10);
        if (!write_exact(dst, row, (size_t)plan.p_pitch)) return false;
    }
    return true;
}

static bool save_bitmap(SDL_Surface *surface, SDL_IOStream *dst, bool closeio, const char *file)
{
    if (!dst && !file) return SDL_InvalidParamError("dst");
    bool ok = false;
    SDL_Surface *image = save_surface(surface);
    if (image && SDL_LockSurface(image)) {
        const int bits = SDL_BITSPERPIXEL(image->format);
        const int count = image->palette ? image->palette->ncolors : 0;
        const bool legacy = SDL_GetHintBoolean(SDL_HINT_BMP_SAVE_LEGACY_FORMAT, false);
        const rv_SdlBmpSave plan = rv_sdl_bmp_save_plan(image->w, image->h, bits, count, legacy);
        Uint8 header[138];
        const RustV_Buffer bytes = { header, sizeof(header) };
        if (!plan.p_size || !image->pixels || image->pitch <= 0 || (Uint64)image->pitch < plan.p_row ||
            (Uint64)image->pitch * image->h > PTRDIFF_MAX ||
            !rv_sdl_bmp_write_header(image->w, image->h, bits, count, legacy, bytes)) {
            bitmap_error(12);
        } else {
            Uint8 *row = (Uint8 *)SDL_malloc((size_t)plan.p_pitch);
            if (row) {
                // Validate and lock the surface before opening or truncating a file.
                if (file) dst = SDL_IOFromFile(file, "wb");
                if (dst) ok = write_rows(dst, image, row, header, plan, bits, count);
                SDL_free(row);
            }
        }
        SDL_UnlockSurface(image);
    }
    if (image && image != surface) SDL_DestroySurface(image);
    if (closeio && dst && !SDL_CloseIO(dst)) ok = false;
    return ok;
}

bool SDL_SaveBMP_IO(SDL_Surface *surface, SDL_IOStream *dst, bool closeio)
{
    return save_bitmap(surface, dst, closeio, NULL);
}

bool SDL_SaveBMP(SDL_Surface *surface, const char *file)
{
    if (!file) return SDL_InvalidParamError("file");
    return save_bitmap(surface, NULL, true, file);
}
