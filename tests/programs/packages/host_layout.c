// SPDX-License-Identifier: GPL-3.0-only
// Keep the host_metrics adapter and RustV counter readers in step with Darwin.
#define _DARWIN_C_SOURCE 1
#include <stddef.h>
#include <mach/mach.h>
#include <mach/mach_host.h>
#include <sys/sysctl.h>
#include <sys/time.h>
#include <unistd.h>

_Static_assert(sizeof(mach_port_t) == 4 && sizeof(mach_msg_type_number_t) == 4, "Mach port or count changed");
_Static_assert(sizeof(integer_t) == 4 && sizeof(kern_return_t) == 4 && KERN_SUCCESS == 0, "Mach result changed");
_Static_assert(HOST_CPU_LOAD_INFO == 3 && HOST_CPU_LOAD_INFO_COUNT == 4, "CPU load flavor changed");
_Static_assert(offsetof(host_cpu_load_info_data_t, cpu_ticks) == 0 && CPU_STATE_IDLE == 2, "CPU counters moved");
_Static_assert(sizeof(((host_cpu_load_info_data_t *)0)->cpu_ticks[0]) == 4, "CPU counter width changed");
_Static_assert(HOST_VM_INFO64 == 4 && HOST_VM_INFO64_COUNT == 38, "VM record changed");
_Static_assert(_Alignof(vm_statistics64_data_t) <= 8, "VM alignment changed");
_Static_assert(offsetof(vm_statistics64_data_t, free_count) == 0, "free count moved");
_Static_assert(sizeof(((vm_statistics64_data_t *)0)->free_count) == 4, "free count width changed");
_Static_assert(sizeof(struct xsw_usage) == 32, "swap record changed");
_Static_assert(offsetof(struct xsw_usage, xsu_total) == 0 && offsetof(struct xsw_usage, xsu_avail) == 8, "swap fields moved");
_Static_assert(sizeof(((struct xsw_usage *)0)->xsu_avail) == 8 && sizeof(((struct xsw_usage *)0)->xsu_total) == 8, "swap counters changed");
_Static_assert(sizeof(struct timeval) == 16 && offsetof(struct timeval, tv_sec) == 0, "boot time moved");
_Static_assert(sizeof(((struct timeval *)0)->tv_sec) == 8 && _SC_PAGESIZE == 29, "boot or page query changed");
