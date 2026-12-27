// SPDX-License-Identifier: GPL-3.0-only
// Check the buffer prefix and host constants used by the RustV BSD watcher.
#include <sys/types.h>
#include <sys/event.h>
#include <sys/stat.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdint.h>
#include <time.h>

#ifdef __NetBSD__
typedef uint32_t field;
typedef size_t count_t;
_Static_assert(EVFILT_VNODE == 3, "NetBSD vnode filter");
#else
typedef uint16_t field;
typedef int count_t;
_Static_assert((uint16_t)EVFILT_VNODE == 0xfffc, "BSD vnode filter");
#endif
struct record {
    uintptr_t ident;
    field filter, flags;
    uint32_t notes;
    uint8_t tail[64];
};

#define SAME(field, name) \
    _Static_assert(offsetof(struct record, field) == offsetof(struct kevent, name) && \
        sizeof(((struct record *)0)->field) == sizeof(((struct kevent *)0)->name), #field)
SAME(ident, ident);
SAME(filter, filter);
SAME(flags, flags);
SAME(notes, fflags);
_Static_assert(sizeof(struct kevent) <= offsetof(struct record, tail) + 64, "event storage");
_Static_assert(_Alignof(struct kevent) <= 16, "event alignment");
_Static_assert((EV_ADD | EV_CLEAR) == 0x21 && EV_ERROR == 0x4000, "vnode changes");
_Static_assert((NOTE_DELETE | NOTE_WRITE | NOTE_EXTEND | NOTE_ATTRIB |
                NOTE_LINK | NOTE_RENAME | NOTE_REVOKE) == 0x7f, "vnode mask");
_Static_assert((O_RDONLY | O_NONBLOCK | O_NOFOLLOW | O_NOCTTY) == 0x8104, "open flags");
_Static_assert(F_SETFD == 2 && FD_CLOEXEC == 1, "descriptor flags");
_Static_assert(S_IFMT == 0xf000 && S_IFREG == 0x8000 && S_IFDIR == 0x4000, "mode");

#if defined(__FreeBSD__) && defined(__i386__)
typedef int32_t seconds_t;
#else
typedef int64_t seconds_t;
#endif
struct timeout { seconds_t seconds; long nanos; };
_Static_assert(sizeof(time_t) == sizeof(seconds_t), "time width");
_Static_assert(sizeof(struct timeout) == sizeof(struct timespec), "timeout storage");
_Static_assert(offsetof(struct timeout, nanos) == offsetof(struct timespec, tv_nsec), "nanoseconds");
typedef int (*event_fn)(int, const struct kevent *, count_t, struct kevent *, count_t,
                        const struct timespec *);
_Static_assert(_Generic(&kevent, event_fn: 1, default: 0), "event count types");
