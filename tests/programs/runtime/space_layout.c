// SPDX-License-Identifier: GPL-3.0-only
// The SDK reads two native words followed by six platform counters. Use
// the large-file entry point on 32-bit GNU targets, including x32.
#define _GNU_SOURCE 1
#include <stddef.h>
#include <stdint.h>
#include <sys/statvfs.h>

#if defined(__linux__) && __SIZEOF_POINTER__ == 4 && (defined(__GLIBC__) || defined(__UCLIBC__))
typedef struct statvfs64 sample;
#else
typedef struct statvfs sample;
#endif

struct prefix {
    unsigned long block, fragment;
#if defined(__APPLE__)
    uint32_t counts[6];
#else
    uint64_t counts[6];
#endif
};
#define SAME(member, field) \
    _Static_assert(offsetof(sample, member) == offsetof(struct prefix, field), #member " offset"); \
    _Static_assert(sizeof(((sample *)0)->member) == sizeof(((struct prefix *)0)->field), #member " width")

SAME(f_bsize, block);
SAME(f_frsize, fragment);
SAME(f_blocks, counts[0]);
SAME(f_bfree, counts[1]);
SAME(f_bavail, counts[2]);
SAME(f_files, counts[3]);
SAME(f_ffree, counts[4]);
SAME(f_favail, counts[5]);
_Static_assert(sizeof(sample) <= 256 && _Alignof(sample) <= 16, "capacity record too large");
