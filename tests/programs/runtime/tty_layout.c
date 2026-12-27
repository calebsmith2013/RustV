// SPDX-License-Identifier: GPL-3.0-only
// Check the system calls and field widths used for terminal prompts and size.
#define _GNU_SOURCE 1
#include <stdint.h>
#include <stddef.h>
#include <termios.h>
#include <sys/ioctl.h>

#if defined(__APPLE__)
typedef unsigned long flag;
#else
typedef uint32_t flag;
#endif
_Static_assert(sizeof(tcflag_t)==sizeof(flag), "termios flag");
_Static_assert(sizeof(struct termios)<=4*sizeof(flag)+256, "termios storage");
_Static_assert(_Alignof(struct termios)<=16, "termios alignment");
_Static_assert(offsetof(struct termios,c_lflag)==3*sizeof(flag), "local flags");
_Static_assert(ECHO==8, "echo");
#if defined(__mips__) && defined(__GLIBC__)
_Static_assert(TCSANOW==0x540e, "immediate mode");
#else
_Static_assert(TCSANOW==0, "immediate mode");
#endif
_Static_assert(sizeof(struct winsize)==8 && _Alignof(struct winsize)<=2, "window size");
_Static_assert(offsetof(struct winsize,ws_row)==0 && offsetof(struct winsize,ws_col)==2, "window fields");
#if defined(__linux__) && !defined(__sparc__) && !defined(__powerpc__) && !defined(__mips__)
_Static_assert(TIOCGWINSZ==0x5413, "window query");
#else
_Static_assert(TIOCGWINSZ==0x40087468, "window query");
#endif
#if defined(__linux__) && !defined(__GLIBC__)
typedef int request;
#else
typedef unsigned long request;
#endif
typedef int (*query)(int,request,...);
_Static_assert(_Generic(&ioctl,query:1,default:0), "request type");
