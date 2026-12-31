MEMORY {
    ram (rwx) : ORIGIN = 0x80000000, LENGTH = 1M
}
SECTIONS {
    .text : { KEEP(*(.start)) *(.text .text.*) *(.rodata .rodata.* .srodata .srodata.*) . = ALIGN(8); } > ram
    .data : { *(.data .data.* .sdata .sdata.*) . = ALIGN(8); } > ram
    .bss (NOLOAD) : { bss_start = .; *(.sbss .sbss.* .bss .bss.* COMMON) . = ALIGN(16); bss_end = .; } > ram
    grz_stack_low = .;
    grz_stack_top = ORIGIN(ram) + LENGTH(ram);
    /DISCARD/ : { *(.comment .note.* .eh_frame .riscv.attributes) }
}
ENTRY(start)
