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

.intel_syntax noprefix
.section .text

.macro ERROR id
.global error\id
.type error\id, @function

error\id:
	push 0 # code (absent)
	push \id
    jmp int_common
.endm

.macro ERROR_CODE id
.global error\id
.type error\id, @function

error\id:
	push \id
    jmp int_common
.endm

.macro IRQ id
.global irq\id
.type irq\id, @function

irq\id:
	push 0 # code (absent)
	push (0x20 + \id)
	jmp int_common
.endm

ERROR 0
ERROR 1
ERROR 2
ERROR 3
ERROR 4
ERROR 5
ERROR 6
ERROR 7
ERROR_CODE 8
ERROR 9
ERROR_CODE 10
ERROR_CODE 11
ERROR_CODE 12
ERROR_CODE 13
ERROR_CODE 14
ERROR 15
ERROR 16
ERROR_CODE 17
ERROR 18
ERROR 19
ERROR 20
ERROR 21
ERROR 22
ERROR 23
ERROR 24
ERROR 25
ERROR 26
ERROR 27
ERROR 28
ERROR 29
ERROR_CODE 30
ERROR 31

IRQ 0
IRQ 1
IRQ 2
IRQ 3
IRQ 4
IRQ 5
IRQ 6
IRQ 7
IRQ 8
IRQ 9
IRQ 10
IRQ 11
IRQ 12
IRQ 13
IRQ 14
IRQ 15

.macro STORE_REGS
    # Reserve space for fs and gs
    sub esp, 8
    push ebp
    push edi
    push esi
    push edx
    push ecx
    push ebx
    push eax
    # eax is saved, so it can be clobbered
    mov eax, fs
    mov [esp + 32], eax
    mov eax, gs
    mov [esp + 28], eax
.endm

.macro LOAD_REGS
    mov eax, [esp + 28]
    mov gs, eax
    mov eax, [esp + 32]
    mov fs, eax
    pop eax
    pop ebx
    pop ecx
    pop edx
    pop esi
    pop edi
    pop ebp
    # Space for fs and gs
    add esp, 8
.endm

.global idt_ignore
.global init_ctx
.global syscall_int
.global idle_task
.type init_ctx, @function
.type syscall_int, @function
.type idle_task, @function

int_common:
STORE_REGS
    cld
	push esp
	call interrupt_handler
	add esp, 4
LOAD_REGS
	add esp, 8
	iretd

init_ctx:
	# Set user data segment
	mov ax, 0x23
	mov es, eax
	mov ds, eax
	mov esp, [esp + 4]
	LOAD_REGS
	add esp, 8
	iretd

idt_ignore:
    iretd

syscall_int:
	cld
	push 0 # code (absent)
	push 0 # interrupt ID (absent)
STORE_REGS

	push esp
	call syscall_handler
	add esp, 4

LOAD_REGS
	add esp, 8
	iretd

idle_task:
1:
    sti
    hlt
    jmp 1b
