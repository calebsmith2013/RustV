// SPDX-License-Identifier: GPL-3.0-only
// Compare the fields and the parameter widths in platform/unix_process.rs.
#define _GNU_SOURCE 1
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <stddef.h>
#include <sys/types.h>
#include <unistd.h>
_Static_assert(sizeof(uid_t) == 4 && sizeof(gid_t) == 4 && sizeof(pid_t) == 4, "id widths");
_Static_assert(sizeof(struct pollfd) == 8 && _Alignof(struct pollfd) == 4, "pollfd");
_Static_assert(offsetof(struct pollfd, fd) == 0 && offsetof(struct pollfd, events) == 4 &&
               offsetof(struct pollfd, revents) == 6, "poll fields");
_Static_assert(POLLIN == 1, "readable");
#if defined(__linux__) && !defined(__ANDROID__)
_Static_assert(sizeof(nfds_t) == sizeof(unsigned long), "Linux descriptor count");
_Static_assert(F_SETFD == 2, "change descriptor flags");
#else
_Static_assert(sizeof(nfds_t) == sizeof(unsigned int), "descriptor count");
#endif
#if defined(HOST_NAME_MAX)
_Static_assert(HOST_NAME_MAX < 1024, "hostname buffer");
#endif
static int check_calls(void) {
    int (*name)(char *, size_t) = gethostname;
    int (*wait)(struct pollfd *, nfds_t, int) = poll;
    return name == 0 || wait == 0;
}
