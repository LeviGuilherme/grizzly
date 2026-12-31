/* The memory of the ATmega328P (src/rt/boards/atmega328p.c). A slice is one
 * address of the working memory, so the constants that a slice may name are
 * copied there at the start; the ones read only by position stay in the
 * program memory (`.progmem`). */
MEMORY {
    flash : ORIGIN = 0, LENGTH = 32K
    ram : ORIGIN = 0x800100, LENGTH = 2K
}
SECTIONS {
    .text : { KEEP(*(.vectors)) *(.progmem .progmem.*) . = ALIGN(2); *(.text .text.*) . = ALIGN(2); } > flash
    .data : { grz_data_start = .; *(.data .data.* .rodata .rodata.*) grz_data_end = .; } > ram AT> flash
    grz_data_from = LOADADDR(.data);
    .bss (NOLOAD) : { *(.bss .bss.* COMMON) grz_bss_end = .; } > ram
    .noinit (NOLOAD) : { KEEP(*(.noinit)) } > ram
    grz_ram_used = SIZEOF(.data) + SIZEOF(.bss) + SIZEOF(.noinit);
    grz_stack_low = .;
    grz_stack_top = ORIGIN(ram) + LENGTH(ram);
    .grz.traps 0 (INFO) : { KEEP(*(.grz.traps)) }
    /DISCARD/ : { *(.comment .note.* .eh_frame) }
}
ENTRY(grz_start)
