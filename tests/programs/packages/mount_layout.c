// SPDX-License-Identifier: GPL-3.0-only
// Check the system ABI used by the macOS adapter on both CPU families.
#define _DARWIN_C_SOURCE 1
#include <stddef.h>
#include <sys/mount.h>

_Static_assert(sizeof(struct statfs) == 2168, "mount record stride changed");
_Static_assert(_Alignof(struct statfs) == 8, "mount alignment changed");
_Static_assert(offsetof(struct statfs, f_flags) == 64, "flags moved");
_Static_assert(offsetof(struct statfs, f_fstypename) == 72, "type moved");
_Static_assert(offsetof(struct statfs, f_mntonname) == 88, "path moved");
_Static_assert(sizeof(((struct statfs *)0)->f_flags) == 4, "flags changed");
_Static_assert(sizeof(((struct statfs *)0)->f_fstypename) == 16, "type changed");
_Static_assert(sizeof(((struct statfs *)0)->f_mntonname) == 1024, "path changed");
_Static_assert(MNT_NOWAIT == 2 && MNT_LOCAL == 0x1000, "mount constants changed");
