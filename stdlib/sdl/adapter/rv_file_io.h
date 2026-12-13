// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

SDL_COMPILE_TIME_ASSERT(rv_file_wait, SDL_IO_STATUS_NOT_READY == 3);

// Keep the callback dispatch, allocator and lifetime of the external SDL
// stream here. RustV chooses the buffer sizes, offsets and retry policy.
void *SDL_LoadFile_IO(SDL_IOStream *src, size_t *datasize, bool closeio)
{
    if (datasize) *datasize = 0;
    CHECK_PARAM(!src) {
        SDL_InvalidParamError("src");
        return NULL;
    }
    rv_SdlIoFlow flow = rv_sdl_io_load(SDL_GetIOSize(src), SDL_SIZE_MAX / 2 - 1);
    size_t allocated = 0;
    char *data = NULL;
    for (;;) {
        if (flow.p_operation == 3) {
            if (!SDL_GetError()[0]) SDL_SetError("Invalid file size or read failure");
            SDL_free(data);
            data = NULL;
            break;
        }
        const size_t need = (size_t)flow.p_capacity + 1;
        if (allocated < need) {
            void *next = SDL_realloc(data, need);
            if (!next) {
                SDL_free(data);
                data = NULL;
                break;
            }
            data = next;
            allocated = need;
        }
        if (!flow.p_operation) {
            data[flow.p_total] = 0;
            if (datasize) *datasize = (size_t)flow.p_total;
            break;
        }
        if (flow.p_operation == 2) SDL_Delay(1);
        const size_t count = SDL_ReadIO(src, data + flow.p_total, (size_t)flow.p_request);
        flow = rv_sdl_io_step(flow, count, SDL_GetIOStatus(src));
    }
    if (closeio) SDL_CloseIO(src);
    return data;
}

bool SDL_SaveFile_IO(SDL_IOStream *src, const void *data, size_t datasize, bool closeio)
{
    CHECK_PARAM(!src) {
        SDL_InvalidParamError("src");
        return false;
    }
    CHECK_PARAM(!data && datasize) {
        SDL_InvalidParamError("data");
        if (closeio) SDL_CloseIO(src);
        return false;
    }
    rv_SdlIoFlow flow = rv_sdl_io_save(datasize);
    while (flow.p_operation == 1 || flow.p_operation == 2) {
        if (flow.p_operation == 2) SDL_Delay(1);
        const size_t count = SDL_WriteIO(src, (const Uint8 *)data + flow.p_total, (size_t)flow.p_request);
        flow = rv_sdl_io_step(flow, count, SDL_GetIOStatus(src));
    }
    const bool success = !flow.p_operation;
    if (!success && !SDL_GetError()[0]) SDL_SetError("Could not write complete file");
    // A buffered file can report a write error only when it is flushed.
    if (closeio && !SDL_CloseIO(src)) return false;
    return success;
}
