/* The memory of the ESP32-S3 (src/rt/boards/esp32s3.c). The fast memory for
 * code and the one for data are the same, seen at two addresses: `ram` begins
 * after the 16 KB of `fast`, and ends where the ROM keeps its own data. Code
 * and constants are at their own place in the flash, after the first 64 KB,
 * which are the head of the image. */
MEMORY {
    fast : ORIGIN = 0x40378000, LENGTH = 16K
    code : ORIGIN = 0x42010000, LENGTH = 4032K
    data : ORIGIN = 0x3C010000, LENGTH = 4032K
    ram : ORIGIN = 0x3FC8C000, LENGTH = 377K
}
PHDRS {
    fast PT_LOAD;
    code PT_LOAD;
    data PT_LOAD;
    start PT_LOAD;
    ram PT_LOAD;
}
SECTIONS {
    .fast : { KEEP(*(.fast.start.literal .literal.fast.start .fast.start)) KEEP(*(.fast.vectors)) *(.literal.fast.text .fast.text.literal .fast.text) } > fast :fast
    .text : { *(.literal .literal.* .text.literal .text .text.*) } > code :code
    .rodata (0x3C000000 + (ADDR(.text) & 0x1FFFFFF) + ALIGN(SIZEOF(.text), 16)) : { *(.rodata .rodata.*) . = ALIGN(4); } > data :data
    .data : { grz_data_start = .; *(.data .data.*) . = ALIGN(4); grz_data_end = .; } > ram AT> data :start
    grz_data_from = LOADADDR(.data);
    grz_flash_end = LOADADDR(.data) + SIZEOF(.data);
    .bss (NOLOAD) : { grz_bss_start = .; *(.bss .bss.* COMMON) . = ALIGN(4); grz_bss_end = .; } > ram :ram
    .noinit (NOLOAD) : { *(.noinit) } > ram :ram
    grz_ram_used = SIZEOF(.data) + SIZEOF(.bss) + SIZEOF(.noinit);
    grz_stack_low = .;
    grz_stack_top = ORIGIN(ram) + LENGTH(ram);
    /DISCARD/ : { *(.xt.* .xtensa.info .comment .eh_frame .eh_frame.* .note.*) }
}
ENTRY(grz_start)
