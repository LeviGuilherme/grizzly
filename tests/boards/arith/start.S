; The start of arith.c: the stack, the initial values and the zeros.
.section .vectors,"ax",@progbits
.global __vectors
__vectors: jmp start
.rept 25
 jmp bad
.endr
.text
bad: reti
.global start
start: eor r1,r1
 out 0x3f,r1
 ldi r28,0xff
 ldi r29,0x08
 out 0x3e,r29
 out 0x3d,r28
 ldi r26,0x00
 ldi r27,0x01
 ldi r30,lo8(__data_load)
 ldi r31,hi8(__data_load)
2: cpi r26,lo8(__data_end)
 ldi r24,hi8(__data_end)
 cpc r27,r24
 breq 3f
 lpm r0,Z+
 st X+,r0
 rjmp 2b
3: ldi r26,lo8(__bss_start)
 ldi r27,hi8(__bss_start)
4: cpi r26,lo8(__bss_end)
 ldi r24,hi8(__bss_end)
 cpc r27,r24
 breq 5f
 st X+,r1
 rjmp 4b
5: call grz_main
1: rjmp 1b
