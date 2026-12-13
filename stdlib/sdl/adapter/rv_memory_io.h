// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

SDL_COMPILE_TIME_ASSERT(rv_memory_origin,
    SDL_IO_SEEK_SET == 0 && SDL_IO_SEEK_CUR == 1 && SDL_IO_SEEK_END == 2);
SDL_COMPILE_TIME_ASSERT(rv_memory_status,
    SDL_IO_STATUS_READY == 0 && SDL_IO_STATUS_ERROR == 1 && SDL_IO_STATUS_EOF == 2);

// SDL owns allocations, properties, callbacks and error text. RustV owns the
// byte cursor, capacity plan, short-transfer policy and overlapping copies.
typedef struct
{
    Uint8 *base;
    size_t position;
    size_t length;
    size_t capacity;
    SDL_PropertiesID props;
    bool dynamic;
} RustV_MemoryStream;

static Sint64 SDLCALL rv_memory_size(void *userdata)
{
    return (Sint64)((RustV_MemoryStream *)userdata)->length;
}

static Sint64 SDLCALL rv_memory_seek(void *userdata, Sint64 offset, SDL_IOWhence origin)
{
    RustV_MemoryStream *m = userdata;
    const Sint64 pos = rv_sdl_io_seek(m->length, m->position, offset, (Uint64)origin);
    if (pos < 0) {
        SDL_SetError("Unknown value for 'whence'");
    } else {
        m->position = (size_t)pos;
    }
    return pos;
}

static size_t SDLCALL rv_memory_read(void *userdata, void *ptr, size_t size, SDL_IOStatus *status)
{
    RustV_MemoryStream *m = userdata;
    if (!ptr || size > SDL_SIZE_MAX / 2) {
        SDL_InvalidParamError(!ptr ? "ptr" : "size");
        *status = SDL_IO_STATUS_ERROR;
        return 0;
    }
    const RustV_View file = { m->base, m->length };
    const RustV_Buffer target = { ptr, size };
    const rv_SdlIoResult step = rv_sdl_io_read(target, file, m->position);
    *status = (SDL_IOStatus)step.p_status;
    m->position = (size_t)step.p_position;
    return (size_t)step.p_count;
}

static size_t SDLCALL rv_memory_write(void *userdata, const void *ptr, size_t size, SDL_IOStatus *status)
{
    RustV_MemoryStream *m = userdata;
    RustV_Buffer file = { m->base, m->capacity };
    const RustV_View source = { ptr, size };
    *status = SDL_IO_STATUS_ERROR;
    if (!ptr || size > SDL_SIZE_MAX / 2) {
        SDL_InvalidParamError(!ptr ? "ptr" : "size");
        return 0;
    }

    // Leave the original bytes and the public pointer valid until the
    // copy succeeds, including when the caller appends part of this file.
    if (m->dynamic && size > m->capacity - m->position) {
        const Sint64 chunk = SDL_GetNumberProperty(m->props, SDL_PROP_IOSTREAM_DYNAMIC_CHUNKSIZE_NUMBER, 0);
        file.size = rv_sdl_io_capacity(m->capacity, m->position, size, (Uint64)chunk, SDL_SIZE_MAX / 2);
        if (!file.size) {
            SDL_SetError("Invalid dynamic memory stream size");
            return 0;
        }
        file.data = SDL_malloc((size_t)file.size);
        if (!file.data) return 0;
        if (m->length) SDL_memcpy(file.data, m->base, m->length);
    }

    const rv_SdlIoResult step = rv_sdl_io_write(file, m->length, m->position, source, m->dynamic);
    if (file.data != m->base) {
        if (step.p_status != SDL_IO_STATUS_READY ||
            !SDL_SetPointerProperty(m->props, SDL_PROP_IOSTREAM_DYNAMIC_MEMORY_POINTER, file.data)) {
            SDL_free(file.data);
            return 0;
        }
        SDL_free(m->base);
        m->base = file.data;
        m->capacity = (size_t)file.size;
    }
    *status = (SDL_IOStatus)step.p_status;
    if (*status == SDL_IO_STATUS_ERROR) SDL_SetError("Memory buffer is full");
    m->position = (size_t)step.p_position;
    m->length = (size_t)step.p_length;
    return (size_t)step.p_count;
}

static bool SDLCALL rv_memory_close(void *userdata)
{
    RustV_MemoryStream *m = userdata;
    if (m->dynamic) {
        // Clearing the pointer property transfers ownership to the caller.
        if (m->props && SDL_GetPointerProperty(m->props, SDL_PROP_IOSTREAM_DYNAMIC_MEMORY_POINTER, NULL) == m->base) {
            SDL_free(m->base);
        }
    } else if (m->props) {
        SDL_free_func release = SDL_GetPointerProperty(m->props, SDL_PROP_IOSTREAM_MEMORY_FREE_FUNC_POINTER, NULL);
        if (release) release(m->base);
    }
    SDL_free(m);
    return true;
}

static SDL_IOStream *rv_memory_open(void *mem, size_t size, bool writable, bool dynamic)
{
    CHECK_PARAM(size && !mem) {
        SDL_InvalidParamError("mem");
        return NULL;
    }
    if (size > SDL_SIZE_MAX / 2) {
        SDL_InvalidParamError("size");
        return NULL;
    }

    RustV_MemoryStream *m = SDL_calloc(1, sizeof(*m));
    if (!m) return NULL;
    m->base = mem;
    m->length = m->capacity = size;
    m->dynamic = dynamic;

    SDL_IOStreamInterface iface;
    SDL_INIT_INTERFACE(&iface);
    iface.size = rv_memory_size;
    iface.seek = rv_memory_seek;
    iface.read = rv_memory_read;
    if (writable) iface.write = rv_memory_write;
    iface.close = rv_memory_close;

    SDL_IOStream *stream = SDL_OpenIO(&iface, m);
    if (!stream) {
        SDL_free(m);
        return NULL;
    }
    m->props = SDL_GetIOProperties(stream);
    if (!m->props || (!dynamic &&
        (!SDL_SetPointerProperty(m->props, SDL_PROP_IOSTREAM_MEMORY_POINTER, mem) ||
         !SDL_SetNumberProperty(m->props, SDL_PROP_IOSTREAM_MEMORY_SIZE_NUMBER, (Sint64)size)))) {
        SDL_CloseIO(stream);
        return NULL;
    }
    return stream;
}

SDL_IOStream *SDL_IOFromMem(void *mem, size_t size)
{
    return rv_memory_open(mem, size, true, false);
}

SDL_IOStream *SDL_IOFromConstMem(const void *mem, size_t size)
{
    return rv_memory_open((void *)mem, size, false, false);
}

SDL_IOStream *SDL_IOFromDynamicMem(void)
{
    return rv_memory_open(NULL, 0, true, true);
}
