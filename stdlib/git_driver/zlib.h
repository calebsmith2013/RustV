/* SPDX-License-Identifier: GPL-3.0-only
 * Private adapter for the calls made by the pinned libgit2 and libssh2.
 * The layout is local to this build. All linked names belong to RustV.
 */
#ifndef RUSTV_GIT_ZLIB_H
#define RUSTV_GIT_ZLIB_H
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef unsigned char Bytef;
typedef unsigned int uInt;
typedef void *voidpf;
typedef voidpf (*alloc_func)(voidpf, uInt, uInt);
typedef void (*free_func)(voidpf, voidpf);
#define z_const const
#define Z_NULL NULL
#define Z_OK 0
#define Z_STREAM_END 1
#define Z_STREAM_ERROR (-2)
#define Z_DATA_ERROR (-3)
#define Z_MEM_ERROR (-4)
#define Z_BUF_ERROR (-5)
#define Z_NO_FLUSH 0
#define Z_PARTIAL_FLUSH 1
#define Z_FINISH 4
#define Z_BEST_SPEED 1
#define Z_DEFAULT_COMPRESSION (-1)
#define Z_DEFLATED 8
#define Z_HUFFMAN_ONLY 2

typedef struct {
    const Bytef *next_in;
    Bytef *next_out;
    uInt avail_in, avail_out;
    const char *msg;
    alloc_func zalloc;
    free_func zfree;
    voidpf opaque;
    Bytef *storage;
    uint32_t mode;
} z_stream;

typedef struct {
    uint64_t status, used, written;
} rustv_git_zresult;

uint32_t rustv_git_zsize(uint32_t mode);
uint32_t rustv_git_crc32(uint32_t previous, const Bytef *input, uint32_t size);
rustv_git_zresult rustv_git_zstep(uint32_t mode, Bytef *storage,
    const Bytef *src, uint32_t size, Bytef *dst, uint32_t capacity, uint32_t flush);
#define crc32 rustv_git_crc32

/* Mode 0 reads. Modes 1 to 10 write at levels 0 to 9. */
static inline int rustv_zreset(z_stream *s)
{
    if (!s || !s->storage)
        return Z_STREAM_ERROR;
    memset(s->storage, 0, rustv_git_zsize(s->mode));
    s->msg = NULL;
    return Z_OK;
}

static inline int rustv_zinit(z_stream *s, uint32_t mode)
{
    uInt size;
    if (!s || mode > 10 || (!!s->zalloc != !!s->zfree))
        return Z_STREAM_ERROR;
    s->mode = mode;
    size = rustv_git_zsize(mode);
    s->storage = s->zalloc ? s->zalloc(s->opaque, 1, size) : malloc(size);
    if (!s->storage)
        return Z_MEM_ERROR;
    return rustv_zreset(s);
}

static inline int rustv_zend(z_stream *s)
{
    if (!s || !s->storage)
        return Z_STREAM_ERROR;
    if (s->zfree)
        s->zfree(s->opaque, s->storage);
    else
        free(s->storage);
    s->storage = NULL;
    return Z_OK;
}

static inline int deflateInit(z_stream *s, int level)
{
    if (level == Z_DEFAULT_COMPRESSION)
        level = 6;
    if (level < 0 || level > 9)
        return Z_STREAM_ERROR;
    return rustv_zinit(s, (uint32_t)level + 1);
}

/* SSH requests a continuous stream without string matches. */
static inline int deflateInit2(z_stream *s, int level, int method, int bits, int mem, int strategy)
{
    if (level != Z_BEST_SPEED || method != Z_DEFLATED || bits != 15 ||
        mem != 8 || strategy != Z_HUFFMAN_ONLY)
        return Z_STREAM_ERROR;
    return deflateInit(s, 0);
}

static inline int rustv_zstep(z_stream *s, int flush, int read_mode)
{
    rustv_git_zresult r;
    if (!s || !s->storage || ((s->mode == 0) != read_mode) ||
        (!s->next_in && s->avail_in) || (!s->next_out && s->avail_out) ||
        (flush != Z_NO_FLUSH && flush != Z_PARTIAL_FLUSH && flush != Z_FINISH))
        return Z_STREAM_ERROR;
    r = rustv_git_zstep(s->mode, s->storage, s->next_in, s->avail_in,
                        s->next_out, s->avail_out, flush == Z_FINISH ? 2 : flush);
    if (r.used > s->avail_in || r.written > s->avail_out)
        return Z_STREAM_ERROR;
    if (r.used)
        s->next_in += r.used;
    if (r.written)
        s->next_out += r.written;
    s->avail_in -= (uInt)r.used;
    s->avail_out -= (uInt)r.written;
    if (r.status == 1)
        return Z_STREAM_END;
    if (r.status == 2) {
        s->msg = "invalid RustV compression stream";
        return read_mode ? Z_DATA_ERROR : Z_STREAM_ERROR;
    }
    if (r.used || r.written)
        return Z_OK;
    /* A pack window may end inside a block even with Z_FINISH. Only
     * reject a second call that cannot advance and has room for output. */
    if (read_mode && flush == Z_FINISH && !s->avail_in && s->avail_out) {
        s->msg = "incomplete zlib stream";
        return Z_DATA_ERROR;
    }
    return Z_BUF_ERROR;
}

#define inflateInit(s) rustv_zinit((s), 0)
#define inflateReset(s) rustv_zreset(s)
#define deflateReset(s) rustv_zreset(s)
#define inflateEnd(s) rustv_zend(s)
#define deflateEnd(s) rustv_zend(s)
#define inflate(s, f) rustv_zstep((s), (f), 1)
#define deflate(s, f) rustv_zstep((s), (f), 0)
#endif
