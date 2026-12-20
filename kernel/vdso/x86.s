/*
 * Copyright 2024 Luc Lenôtre
 *
 * This file is part of Maestro.
 *
 * Maestro is free software: you can redistribute it and/or modify it under the
 * terms of the GNU General Public License as published by the Free Software
 * Foundation, either version 3 of the License, or (at your option) any later
 * version.
 *
 * Maestro is distributed in the hope that it will be useful, but WITHOUT ANY
 * WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR
 * A PARTICULAR PURPOSE. See the GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License along with
 * Maestro. If not, see <https://www.gnu.org/licenses/>.
 */

/*
 * NOTE: For now, the vDSO forwards everything towards system calls.
 * Later optimization should use shared memory pages with the kernel to avoid this.
 */

.intel_syntax noprefix

.section .text

.global __kernel_vsyscall
.global __kernel_rt_sigreturn
.global __kernel_sigreturn
.global __vdso_clock_gettime
.global __vdso_clock_gettime64
.global __vdso_gettimeofday
.global __vdso_time

.type __vdso_clock_gettime, @function
.type __vdso_clock_gettime64, @function
.type __vdso_gettimeofday, @function
.type __vdso_time, @function

__kernel_vsyscall:
	int 0x80
	ret

__kernel_sigreturn:
	add esp, 4
	mov eax, 119
	int 0x80

__kernel_rt_sigreturn:
	mov eax, 173
	int 0x80

# int clock_gettime(clockid_t clockid, struct timespec32 *tp)
__vdso_clock_gettime:
	push ebx
	mov ebx, [esp + 8]
	mov ecx, [esp + 12]
	mov eax, 265
	int 0x80
	pop ebx
	ret

# int clock_gettime64(clockid_t clockid, struct timespec64 *tp)
__vdso_clock_gettime64:
	push ebx
	mov ebx, [esp + 8]
	mov ecx, [esp + 12]
	mov eax, 403
	int 0x80
	pop ebx
	ret

__vdso_gettimeofday:
	# TODO implement the gettimeofday system call
	ud2

# time_t time(time_t *tloc)
__vdso_time:
	push ebx
	mov ebx, [esp + 8]
	mov eax, 13
	int 0x80
	pop ebx
	ret
