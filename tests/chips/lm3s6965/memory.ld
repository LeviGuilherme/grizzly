MEMORY {
    flash (rx) : ORIGIN = 0x00000000, LENGTH = 256K
    ram (rwx) : ORIGIN = 0x20000000, LENGTH = 64K
}
SECTIONS {
    .text : { KEEP(*(.vectors)) *(.text .text.*) *(.rodata .rodata.*) . = ALIGN(4); } > flash
    .data : { data_start = .; *(.data .data.*) . = ALIGN(4); data_end = .; } > ram AT> flash
    data_from = LOADADDR(.data);
    .bss (NOLOAD) : { bss_start = .; *(.bss .bss.* COMMON) . = ALIGN(8); bss_end = .; } > ram
    grz_stack_low = .;
    grz_stack_top = ORIGIN(ram) + LENGTH(ram);
    /DISCARD/ : { *(.ARM.exidx .ARM.exidx.* .comment .note.*) }
}
ENTRY(start)
