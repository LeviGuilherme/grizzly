MEMORY { flash : ORIGIN = 0, LENGTH = 32K
 ram : ORIGIN = 0x800100, LENGTH = 2K }
SECTIONS { .text : { *(.vectors) *(.text*) } > flash
 .data : { *(.data*) *(.rodata*) } > ram AT> flash
 .bss (NOLOAD) : { *(.bss*) *(.noinit*) } > ram }
