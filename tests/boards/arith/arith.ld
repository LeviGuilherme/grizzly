MEMORY { flash : ORIGIN = 0, LENGTH = 32K
 ram : ORIGIN = 0x800100, LENGTH = 2K }
SECTIONS { .text : { *(.vectors) *(.text*) } > flash
 .data : { *(.data*) *(.rodata*) } > ram AT> flash
 __data_load = LOADADDR(.data); __data_end = ADDR(.data) + SIZEOF(.data);
 .bss (NOLOAD) : { __bss_start = .; *(.bss*) *(COMMON) __bss_end = .; } > ram }
