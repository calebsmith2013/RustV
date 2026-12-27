// SPDX-License-Identifier: GPL-3.0-only
// Verify the constants selected by _unix_sample_flags and the sysconf fallback.
#define _GNU_SOURCE 1
#include <fcntl.h>
#include <unistd.h>

_Static_assert(_SC_NPROCESSORS_ONLN == 84, "online CPU selector changed");
#if defined(__arm__) || defined(__aarch64__) || defined(__m68k__) || defined(__powerpc__)
_Static_assert(O_NOFOLLOW == 0x8000 && O_NONBLOCK == 0x800, "ARM, m68k or PowerPC flags changed");
#elif defined(__mips__)
_Static_assert(O_NOFOLLOW == 0x20000 && O_NONBLOCK == 0x80, "MIPS flags changed");
#elif defined(__sparc__)
_Static_assert(O_NOFOLLOW == 0x20000 && O_NONBLOCK == 0x4000, "SPARC flags changed");
#else
_Static_assert(O_NOFOLLOW == 0x20000 && O_NONBLOCK == 0x800, "generic flags changed");
#endif
