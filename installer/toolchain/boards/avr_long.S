; Products and divisions of 32 bits for the AVR, with the registers that Clang
; and GCC expect of these names. LLVM's compiler-rt has the ones of 8 and 16
; bits, and not these.
;
; SPDX-License-Identifier: MIT-0

.text

; r25:r22 = r25:r22 * r21:r18. Only r0, r26, r27, r30 and r31 change besides.
.section .text.__mulsi3,"ax",@progbits
.global __mulsi3
.type __mulsi3, @function
__mulsi3:
    movw r30, r22          ; a0 a1
    movw r26, r24          ; a2 a3
    mul  r30, r18          ; a0*b0
    movw r22, r0
    mul  r26, r18          ; a2*b0
    movw r24, r0
    mul  r27, r18          ; a3*b0
    add  r25, r0
    mul  r30, r20          ; a0*b2
    add  r24, r0
    adc  r25, r1
    mul  r30, r21          ; a0*b3
    add  r25, r0
    mul  r31, r20          ; a1*b2
    add  r25, r0
    mul  r26, r19          ; a2*b1
    add  r25, r0
    clr  r26
    mul  r31, r19          ; a1*b1
    add  r24, r0
    adc  r25, r1
    mul  r31, r18          ; a1*b0
    add  r23, r0
    adc  r24, r1
    adc  r25, r26
    mul  r30, r19          ; a0*b1
    add  r23, r0
    adc  r24, r1
    adc  r25, r26
    clr  r1
    ret

; r21:r18 = r25:r22 / r21:r18, and r25:r22 = the remainder.
.section .text.__udivmodsi4,"ax",@progbits
.global __udivmodsi4
.type __udivmodsi4, @function
__udivmodsi4:
    push r16
    push r17
    movw r26, r24          ; the high half of the number, r27:r26
    movw r30, r22          ; the low half, r31:r30
    clr  r22               ; the remainder
    clr  r23
    movw r24, r22
    ldi  r16, 32
1:  lsl  r30
    rol  r31
    rol  r26
    rol  r27
    rol  r22
    rol  r23
    rol  r24
    rol  r25
    brcs 2f                ; the remainder has 33 bits: it is larger
    cp   r22, r18
    cpc  r23, r19
    cpc  r24, r20
    cpc  r25, r21
    brcs 3f
2:  sub  r22, r18
    sbc  r23, r19
    sbc  r24, r20
    sbc  r25, r21
    ori  r30, 1
3:  dec  r16
    brne 1b
    movw r18, r30
    movw r20, r26
    pop  r17
    pop  r16
    ret

; The same with a sign: the quotient is cut towards zero, and the remainder has
; the sign of the number.
.section .text.__divmodsi4,"ax",@progbits
.global __divmodsi4
.type __divmodsi4, @function
__divmodsi4:
    push r17
    mov  r17, r25          ; the sign of the remainder
    push r21               ; and the one of the divisor
    sbrc r25, 7
    rcall .Lneg_number
    sbrc r21, 7
    rcall .Lneg_divisor
    call __udivmodsi4
    pop  r0
    eor  r0, r17
    sbrc r0, 7
    rcall .Lneg_divisor
    sbrc r17, 7
    rcall .Lneg_number
    pop  r17
    ret
.Lneg_number:
    com  r25
    com  r24
    com  r23
    neg  r22
    sbci r23, 0xff
    sbci r24, 0xff
    sbci r25, 0xff
    ret
.Lneg_divisor:
    com  r21
    com  r20
    com  r19
    neg  r18
    sbci r19, 0xff
    sbci r20, 0xff
    sbci r21, 0xff
    ret
