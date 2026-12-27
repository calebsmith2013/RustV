// SPDX-License-Identifier: GPL-3.0-only
// Check core/fs/temporary_unix.rv against the libc and kernel headers.
#define _GNU_SOURCE 1
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

_Static_assert(EINVAL == 22, "invalid argument");
#if defined(__APPLE__)
_Static_assert(O_DIRECTORY == 0x100000 && O_CLOEXEC == 0x1000000, "scoped handles");
_Static_assert(O_NONBLOCK == 4 && O_NOFOLLOW == 0x100, "nonblocking sample");
_Static_assert(RENAME_EXCL == 4, "exclusive rename");
_Static_assert(ENOSYS == 78 && EOPNOTSUPP == 102 && ENOTSUP == 45, "rename fallback");
_Static_assert(EILSEQ == 92, "invalid path encoding");
#else
#include <sys/syscall.h>
#include <linux/fs.h>
_Static_assert(RENAME_NOREPLACE == 1 && AT_FDCWD == -100, "rename arguments");
_Static_assert(ENOENT == 2 && EISDIR == 21, "old kernel");
_Static_assert(O_RDWR == 2, "writable temporary file");
#if defined(__mips__)
_Static_assert(O_EXCL == 0x400 && EOPNOTSUPP == 122 && ENOSYS == 89, "MIPS");
#elif defined(__sparc__)
_Static_assert(O_EXCL == 0x800 && EOPNOTSUPP == 45 && ENOSYS == 90, "SPARC");
#else
_Static_assert(O_EXCL == 0x80 && EOPNOTSUPP == 95 && ENOSYS == 38, "Linux");
#endif
#if defined(__sparc__)
_Static_assert(O_TMPFILE == (0x2000000 | O_DIRECTORY), "SPARC tmpfile");
#else
_Static_assert(O_TMPFILE == (0x400000 | O_DIRECTORY), "Linux tmpfile");
#endif
#define CHECK_CALLS(rename, random) \
    _Static_assert(SYS_renameat2 == (rename) && SYS_getrandom == (random), "system call numbers")
#if defined(__i386__)
CHECK_CALLS(353, 355);
#elif defined(__x86_64__) && defined(__ILP32__)
CHECK_CALLS(0x4000013c, 0x4000013e);
#elif defined(__x86_64__)
CHECK_CALLS(316, 318);
#elif defined(__arm__)
CHECK_CALLS(382, 384);
#elif defined(__m68k__)
CHECK_CALLS(351, 352);
#elif defined(__mips__) && _MIPS_SIM == _ABI64
CHECK_CALLS(5311, 5313);
#elif defined(__mips__) && _MIPS_SIM == _ABIN32
CHECK_CALLS(6315, 6317);
#elif defined(__mips__)
CHECK_CALLS(4351, 4353);
#elif defined(__powerpc__)
CHECK_CALLS(357, 359);
#elif defined(__s390x__)
CHECK_CALLS(347, 349);
#elif defined(__sparc__)
CHECK_CALLS(345, 347);
#else
CHECK_CALLS(276, 278);
#endif
#endif
