// SPDX-License-Identifier: GPL-3.0-only
// Validate the Windows records and selectors used for private SDK files.
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <aclapi.h>
#include <sddl.h>
#include <wincrypt.h>
#include <stddef.h>

// platform/tcp_open.rs passes either of these records to connect.
_Static_assert(AF_INET == 2 && SOCK_STREAM == 1, "TCP stream kind");
_Static_assert(sizeof(struct sockaddr_in) == 16 && sizeof(struct sockaddr_in6) == 28, "TCP addresses");
_Static_assert(offsetof(struct sockaddr_in, sin_port) == 2 && offsetof(struct sockaddr_in, sin_addr) == 4, "IPv4 address");
_Static_assert(offsetof(struct sockaddr_in6, sin6_port) == 2 && offsetof(struct sockaddr_in6, sin6_flowinfo) == 4, "IPv6 port");
_Static_assert(offsetof(struct sockaddr_in6, sin6_addr) == 8 && offsetof(struct sockaddr_in6, sin6_scope_id) == 24, "IPv6 address");
_Static_assert(AF_INET6 == 23 && offsetof(struct sockaddr_in6, sin6_family) == 0, "Winsock address family");
_Static_assert(WSA_FLAG_OVERLAPPED == 1 && WSA_FLAG_NO_HANDLE_INHERIT == 0x80, "Winsock flags");
_Static_assert(sizeof(SOCKET) == sizeof(void *) && sizeof(WSAPOLLFD) == 2 * sizeof(SOCKET), "poll stride");
_Static_assert(offsetof(WSAPOLLFD, fd) == 0 && offsetof(WSAPOLLFD, events) == sizeof(SOCKET), "poll socket");
_Static_assert(offsetof(WSAPOLLFD, revents) == sizeof(SOCKET) + 2, "poll result");
_Static_assert(POLLRDNORM == 0x0100 && POLLWRNORM == 0x0010, "poll flags");

_Static_assert(sizeof(SECURITY_ATTRIBUTES) == 3 * sizeof(void *), "attribute layout changed");
_Static_assert(offsetof(SECURITY_ATTRIBUTES, lpSecurityDescriptor) == sizeof(void *), "descriptor moved");
_Static_assert(offsetof(SECURITY_ATTRIBUTES, bInheritHandle) == 2 * sizeof(void *), "inherit bit moved");
_Static_assert(sizeof(TOKEN_USER) == 2 * sizeof(void *) && offsetof(TOKEN_USER, User.Sid) == 0, "user SID moved");
_Static_assert(sizeof(ACL) == 8 && offsetof(ACL, AceCount) == 4, "ACL layout changed");
_Static_assert(sizeof(ACE_HEADER) == 4 && offsetof(ACE_HEADER, AceSize) == 2, "ACE header changed");
_Static_assert(offsetof(ACCESS_ALLOWED_ACE, SidStart) == 8, "allowed SID moved");
_Static_assert(ACCESS_ALLOWED_ACE_TYPE == 0 && ACCESS_DENIED_ACE_TYPE == 1, "ACE kinds changed");
_Static_assert(offsetof(SID, SubAuthorityCount) == 1 && offsetof(SID, SubAuthority) == 8, "SID layout changed");
_Static_assert(WinLocalSystemSid == 22 && WinBuiltinAdministratorsSid == 26, "principal IDs changed");
_Static_assert(SE_FILE_OBJECT == 1 && SDDL_REVISION_1 == 1 && TokenUser == 1 && TOKEN_QUERY == 8, "selector changed");
_Static_assert(OWNER_SECURITY_INFORMATION == 1 && DACL_SECURITY_INFORMATION == 4, "query flags changed");
_Static_assert(GENERIC_READ == 0x80000000 && GENERIC_WRITE == 0x40000000, "access changed");
_Static_assert(FILE_FLAG_OPEN_REPARSE_POINT == 0x00200000 && FILE_ATTRIBUTE_REPARSE_POINT == 0x400, "link flags changed");
_Static_assert(CREATE_NEW == 1 && OPEN_ALWAYS == 4, "creation flags changed");
_Static_assert((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE) == 7, "sharing changed");
_Static_assert(sizeof(DATA_BLOB) == 2 * sizeof(void *) && offsetof(DATA_BLOB, pbData) == sizeof(void *), "blob layout changed");
_Static_assert(CRYPTPROTECT_UI_FORBIDDEN == 1, "provider flag changed");

// Local byte streams notify a shared completion port on success or error.
_Static_assert(sizeof(OVERLAPPED) == 3 * sizeof(void *) + 8, "pipe control layout");
_Static_assert(offsetof(OVERLAPPED, Offset) == 2 * sizeof(void *), "pipe offsets");
_Static_assert(offsetof(OVERLAPPED, hEvent) == 2 * sizeof(void *) + 8, "pipe event");
_Static_assert(PIPE_ACCESS_DUPLEX == 3 && PIPE_REJECT_REMOTE_CLIENTS == 8, "local byte stream");
_Static_assert(PIPE_UNLIMITED_INSTANCES == 255 && OPEN_EXISTING == 3, "pipe instances");
_Static_assert(FILE_FLAG_FIRST_PIPE_INSTANCE == 0x80000 && FILE_FLAG_OVERLAPPED == 0x40000000, "pipe open flags");
_Static_assert((SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION) == 0x110000, "identification only");
_Static_assert(ERROR_PIPE_CONNECTED == 535 && ERROR_PIPE_BUSY == 231, "connection status");
_Static_assert(ERROR_IO_PENDING == 997 && ERROR_OPERATION_ABORTED == 995, "asynchronous requests");
_Static_assert(ERROR_BROKEN_PIPE == 109 && ERROR_NO_DATA == 232 && ERROR_PIPE_NOT_CONNECTED == 233, "end of pipe");
