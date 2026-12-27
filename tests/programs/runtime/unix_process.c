// SPDX-License-Identifier: GPL-3.0-only
// Compare process and socket records against the target SDK.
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
#include <netinet/in.h>

#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__linux__)
// platform/tcp_open.rv passes either of these records to connect.
_Static_assert(AF_INET == 2 && SOCK_STREAM == 1, "TCP stream kind");
_Static_assert(sizeof(struct sockaddr_in) == 16 && sizeof(struct sockaddr_in6) == 28, "TCP addresses");
_Static_assert(offsetof(struct sockaddr_in, sin_port) == 2 && offsetof(struct sockaddr_in, sin_addr) == 4, "IPv4 address");
_Static_assert(offsetof(struct sockaddr_in6, sin6_port) == 2 && offsetof(struct sockaddr_in6, sin6_flowinfo) == 4, "IPv6 port");
_Static_assert(offsetof(struct sockaddr_in6, sin6_addr) == 8 && offsetof(struct sockaddr_in6, sin6_scope_id) == 24, "IPv6 address");
#if defined(__APPLE__) || defined(__FreeBSD__)
_Static_assert(offsetof(struct sockaddr_in, sin_family) == 1 && offsetof(struct sockaddr_in6, sin6_family) == 1, "BSD address family");
_Static_assert(SOL_SOCKET == 0xffff && EINPROGRESS == 36, "BSD socket options");
#if defined(__FreeBSD__)
_Static_assert(AF_INET6 == 28 && SO_NOSIGPIPE == 0x0800 && SOCK_CLOEXEC == 0x10000000, "FreeBSD TCP constants");
#else
_Static_assert(AF_INET6 == 30 && SO_NOSIGPIPE == 0x1022, "Apple TCP constants");
#endif
#else
_Static_assert(AF_INET6 == 10 && offsetof(struct sockaddr_in6, sin6_family) == 0, "Linux TCP constants");
#endif
#endif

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
