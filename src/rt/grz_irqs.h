/* The interrupts of a processor that a package describes
 * (specs/040-c-both-ways): `grz_off` turns them off and gives how they were,
 * `grz_on` leaves them so again, and `grz_chip_on` turns them on, with the
 * ones that were waiting taken before the next instruction.
 *
 * SPDX-License-Identifier: MIT-0 */
#ifndef GRZ_IRQS_H
#define GRZ_IRQS_H
typedef size_t grz_irqs_t;
#if defined(__arm__) && __ARM_ARCH_PROFILE == 'M'
#define GRZ_IRQS_OFF "mrs %0, primask\n\tcpsid i"
#define GRZ_IRQS_ON "cpsie i\n\tisb"
#define GRZ_IRQS_WERE_ON(was) (((was) & 1) == 0)
#elif defined(__arm__)
#define GRZ_IRQS_OFF "mrs %0, cpsr\n\tcpsid i"
#define GRZ_IRQS_ON "cpsie i\n\tisb"
#define GRZ_IRQS_WERE_ON(was) (((was) & 0x80) == 0)
#elif defined(__aarch64__)
#define GRZ_IRQS_OFF "mrs %0, daif\n\tmsr daifset, #2"
#define GRZ_IRQS_ON "msr daifclr, #2\n\tisb"
#define GRZ_IRQS_WERE_ON(was) (((was) & 0x80) == 0)
#elif defined(__riscv)
/* `mstatus`, by its number: the names need an extension of the assembler that
 * each version of it calls in another way. */
#define GRZ_IRQS_OFF ".option push\n\t.option arch, +zicsr\n\tcsrrci %0, 0x300, 8\n\t.option pop"
#define GRZ_IRQS_ON ".option push\n\t.option arch, +zicsr\n\tcsrsi 0x300, 8\n\t.option pop"
#define GRZ_IRQS_WERE_ON(was) (((was) & 8) != 0)
#elif defined(__x86_64__)
#define GRZ_IRQS_OFF "pushfq\n\tpopq %0\n\tcli"
#define GRZ_IRQS_ON "sti\n\tnop"
#define GRZ_IRQS_WERE_ON(was) (((was) & 0x200) != 0)
#elif defined(__XTENSA__)
#define GRZ_IRQS_OFF "rsil %0, 3"
#define GRZ_IRQS_ON "rsil a15, 0\n\trsync"
#define GRZ_IRQS_WERE_ON(was) (((was) & 15) == 0)
#else
#error "a processor with no interrupts here"
#endif

static inline grz_irqs_t grz_off(void) {
    grz_irqs_t was;
    __asm__ volatile(GRZ_IRQS_OFF : "=r"(was) : : "memory");
    return was;
}
static inline void grz_chip_on(void) {
#if defined(__XTENSA__)
    __asm__ volatile(GRZ_IRQS_ON : : : "a15", "memory");
#else
    __asm__ volatile(GRZ_IRQS_ON : : : "memory");
#endif
}
static inline bool grz_were_on(grz_irqs_t was) { return GRZ_IRQS_WERE_ON(was); }
static inline void grz_on(grz_irqs_t was) {
    if (grz_were_on(was)) grz_chip_on();
    else __asm__ volatile("" : : : "memory");
}
#endif
