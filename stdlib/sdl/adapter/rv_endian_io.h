// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

// Exactly one call through the stream interface per integer. SDL permits
// a null result pointer to skip a word. Even a short read sets the value.
#define RV_IO_INTEGER(reader, writer, type, big) \
    bool reader(SDL_IOStream *src, type *value) \
    { \
        Uint8 data[sizeof(type)] = { 0 }; \
        const RustV_View word = { data, sizeof(data) }; \
        const size_t read = SDL_ReadIO(src, data, sizeof(data)); \
        if (value) *value = (type)rv_sdl_io_integer(word, big); \
        return read == sizeof(data); \
    } \
    bool writer(SDL_IOStream *dst, type value) \
    { \
        Uint8 data[sizeof(type)]; \
        const RustV_Buffer word = { data, sizeof(data) }; \
        return rv_sdl_io_put(word, (Uint64)value, big) && \
               SDL_WriteIO(dst, data, sizeof(data)) == sizeof(data); \
    }

RV_IO_INTEGER(SDL_ReadU8, SDL_WriteU8, Uint8, false)
RV_IO_INTEGER(SDL_ReadS8, SDL_WriteS8, Sint8, false)
RV_IO_INTEGER(SDL_ReadU16LE, SDL_WriteU16LE, Uint16, false)
RV_IO_INTEGER(SDL_ReadS16LE, SDL_WriteS16LE, Sint16, false)
RV_IO_INTEGER(SDL_ReadU16BE, SDL_WriteU16BE, Uint16, true)
RV_IO_INTEGER(SDL_ReadS16BE, SDL_WriteS16BE, Sint16, true)
RV_IO_INTEGER(SDL_ReadU32LE, SDL_WriteU32LE, Uint32, false)
RV_IO_INTEGER(SDL_ReadS32LE, SDL_WriteS32LE, Sint32, false)
RV_IO_INTEGER(SDL_ReadU32BE, SDL_WriteU32BE, Uint32, true)
RV_IO_INTEGER(SDL_ReadS32BE, SDL_WriteS32BE, Sint32, true)
RV_IO_INTEGER(SDL_ReadU64LE, SDL_WriteU64LE, Uint64, false)
RV_IO_INTEGER(SDL_ReadS64LE, SDL_WriteS64LE, Sint64, false)
RV_IO_INTEGER(SDL_ReadU64BE, SDL_WriteU64BE, Uint64, true)
RV_IO_INTEGER(SDL_ReadS64BE, SDL_WriteS64BE, Sint64, true)
#undef RV_IO_INTEGER
