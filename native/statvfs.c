#define _FILE_OFFSET_BITS 64
#include <stdint.h>
#include <errno.h>
#include <sys/statvfs.h>

/* Keep the platform's struct layout inside the translation unit that owns it. */
int rustv_statvfs(const char *path, uint64_t out[7]) {
    struct statvfs stats;
    if (statvfs(path, &stats) != 0) return errno;
    out[0] = stats.f_frsize;
    out[1] = stats.f_blocks;
    out[2] = stats.f_bfree;
    out[3] = stats.f_bavail;
    out[4] = stats.f_files;
    out[5] = stats.f_ffree;
    out[6] = stats.f_favail;
    return 0;
}
