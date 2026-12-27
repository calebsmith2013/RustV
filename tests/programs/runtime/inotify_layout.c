// SPDX-License-Identifier: GPL-3.0-only
// Linux inotify values and record fields used by core/fs/inotify.rv.
#define _GNU_SOURCE 1
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <sys/inotify.h>
_Static_assert(IN_CLOEXEC == O_CLOEXEC && IN_NONBLOCK == O_NONBLOCK, "initialization flags");
_Static_assert(IN_MODIFY == 2 && IN_ATTRIB == 4 && IN_MOVED_FROM == 64 && IN_MOVED_TO == 128,
               "edit events");
_Static_assert(IN_CREATE == 256 && IN_DELETE == 512 && IN_DELETE_SELF == 1024 && IN_MOVE_SELF == 2048,
               "entry events");
_Static_assert(IN_UNMOUNT == 0x2000 && IN_Q_OVERFLOW == 0x4000 && IN_IGNORED == 0x8000,
               "reset events");
_Static_assert(IN_ONLYDIR == 0x1000000 && IN_DONT_FOLLOW == 0x2000000 && IN_ISDIR == 0x40000000,
               "directory flags");
_Static_assert(ENOENT == 2 && ENOTDIR == 20, "missing child");
#if defined(__mips__)
_Static_assert(ELOOP == 90, "MIPS link");
#elif defined(__sparc__)
_Static_assert(ELOOP == 62, "SPARC link");
#else
_Static_assert(ELOOP == 40, "Linux link");
#endif
_Static_assert(offsetof(struct inotify_event, wd) == 0 && offsetof(struct inotify_event, mask) == 4 &&
               offsetof(struct inotify_event, cookie) == 8 && offsetof(struct inotify_event, len) == 12 &&
               offsetof(struct inotify_event, name) == 16, "event fields");
