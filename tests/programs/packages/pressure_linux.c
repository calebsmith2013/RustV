// SPDX-License-Identifier: GPL-3.0-only
// Keep the Linux directory handles and native/system/linux.rv statfs prefix
// in sync with the selected target's headers.
#define _GNU_SOURCE 1
#include <fcntl.h>
#include <stddef.h>
#include <sys/vfs.h>
#include <linux/magic.h>

_Static_assert(PROC_SUPER_MAGIC == 0x9fa0, "procfs identifier changed");
_Static_assert(CGROUP2_SUPER_MAGIC == 0x63677270, "cgroup2 identifier changed");
#if defined(__arm__) || defined(__aarch64__) || defined(__m68k__) || defined(__powerpc__)
_Static_assert(O_DIRECTORY == 0x4000, "directory flag changed");
#else
_Static_assert(O_DIRECTORY == 0x10000, "directory flag changed");
#endif
#if defined(__sparc__)
_Static_assert(O_CLOEXEC == 0x400000 && O_PATH == 0x1000000, "SPARC descriptor flags changed");
#else
_Static_assert(O_CLOEXEC == 0x80000 && O_PATH == 0x200000, "descriptor flags changed");
#endif
#if defined(__s390x__)
#define KIND_WIDTH 4
#elif defined(__x86_64__) && defined(__GLIBC__)
#define KIND_WIDTH 8
#else
#define KIND_WIDTH sizeof(long)
#endif
_Static_assert(offsetof(struct statfs, f_type) == 0, "statfs prefix changed");
_Static_assert(sizeof(((struct statfs *)0)->f_type) == KIND_WIDTH, "filesystem word width changed");
_Static_assert(sizeof(struct statfs) <= 256 && _Alignof(struct statfs) <= 16, "statfs buffer too small");
#if defined(__GLIBC__) && __SIZEOF_POINTER__ == 4
_Static_assert(offsetof(struct statfs64, f_type) == 0, "statfs64 prefix changed");
_Static_assert(sizeof(((struct statfs64 *)0)->f_type) == KIND_WIDTH, "statfs64 word width changed");
_Static_assert(sizeof(struct statfs64) <= 256 && _Alignof(struct statfs64) <= 16, "statfs64 buffer too small");
#endif
