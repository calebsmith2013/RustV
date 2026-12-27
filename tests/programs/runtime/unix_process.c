// SPDX-License-Identifier: GPL-3.0-only
// Compare the fields and the parameter widths in platform/unix_process.rs.
#define _GNU_SOURCE 1
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <stddef.h>
#include <sys/types.h>
#include <unistd.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <errno.h>
#if defined(__APPLE__) || (defined(__linux__) && (defined(__i386__) || defined(__x86_64__) || defined(__aarch64__) || defined(__arm__) || defined(__riscv)))
_Static_assert(AF_UNIX == 1 && SOCK_STREAM == 1, "local socket kind");
_Static_assert(offsetof(struct sockaddr_un, sun_path) == 2, "local address fields");
_Static_assert(sizeof(socklen_t) == 4, "local address length");
#if defined(__APPLE__)
_Static_assert(sizeof(struct sockaddr_un) == 106 && offsetof(struct sockaddr_un, sun_family) == 1, "Apple local address");
_Static_assert(F_SETFD == 2 && FD_CLOEXEC == 1 && EINPROGRESS == 36, "Apple socket flags");
#else
_Static_assert(sizeof(struct sockaddr_un) == 110 && offsetof(struct sockaddr_un, sun_family) == 0, "Linux local address");
_Static_assert(SOCK_CLOEXEC == 02000000 && EINPROGRESS == 115, "Linux socket flags");
#endif
#endif
_Static_assert(sizeof(uid_t) == 4 && sizeof(gid_t) == 4 && sizeof(pid_t) == 4, "id widths");
_Static_assert(sizeof(struct pollfd) == 8 && _Alignof(struct pollfd) == 4, "pollfd");
_Static_assert(offsetof(struct pollfd, fd) == 0 && offsetof(struct pollfd, events) == 4 &&
               offsetof(struct pollfd, revents) == 6, "poll fields");
_Static_assert(POLLIN == 1, "readable");
_Static_assert(POLLOUT == 4, "writable");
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
