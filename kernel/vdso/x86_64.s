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

.global __vdso_clock_gettime
.global __vdso_gettimeofday
.global __vdso_time

.type __vdso_clock_gettime, @function
.type __vdso_gettimeofday, @function
.type __vdso_time, @function

# int clock_gettime(clockid_t clockid, struct timespec *tp)
__vdso_clock_gettime:
	mov eax, 228
	syscall
	ret

# int gettimeofday(struct timeval *tv, struct timezone *tz)
__vdso_gettimeofday:
	# TODO implement the gettimeofday system call
	ud2

# time_t time(time_t *tloc)
__vdso_time:
	mov eax, 201
	syscall
	ret
