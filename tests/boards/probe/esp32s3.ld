ENTRY(start)
MEMORY { iram : ORIGIN = 0x40378000, LENGTH = 64K  dram : ORIGIN = 0x3FC98000, LENGTH = 64K }
SECTIONS {
 .text : { *(.literal*) *(.text*) } > iram
 .data : { *(.rodata*) *(.data*) . = ALIGN(4); } > dram
 .bss (NOLOAD) : { _bss_start = .; *(.bss*) . = ALIGN(4); _bss_end = .; } > dram
 /DISCARD/ : { *(.xt.*) *(.xtensa.info) *(.comment) *(.eh_frame*) }
}
