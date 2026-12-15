# Size on the Arduino Uno

- Compiler: avr-gcc (GCC) 7.3.0, flags `-mmcu=atmega328p -DF_CPU=16000000UL -Os -std=c11 -Wall -Werror`
- Limits of the ATmega328P: 32768 bytes of program memory, 2048 bytes of working memory
- Program memory is `.text` + `.data`; working memory is `.data` + `.bss` + `.noinit`, without the stack

| Program | Version | Program memory, bytes (% of chip) | Working memory, bytes (% of chip) | Program memory ratio to C |
| --- | --- | --- | --- | --- |
| blink | plain C | 196 (0.6%) | 2 (0.1%) | 1.00 |
| blink | Grizzly, as emitted today: trap text in RAM, 64-bit index checks | 376 (1.1%) | 34 (1.7%) | 1.92 |
| blink | Grizzly, + constants in program memory | 358 (1.1%) | 2 (0.1%) | 1.83 |
| blink | Grizzly, + traps keep only number and line | 230 (0.7%) | 5 (0.2%) | 1.17 |
| blink | Grizzly, + 16-bit usize | 230 (0.7%) | 5 (0.2%) | 1.17 |
| echo | plain C | 260 (0.8%) | 0 (0.0%) | 1.00 |
| echo | Grizzly, as emitted today: trap text in RAM, 64-bit index checks | 650 (2.0%) | 38 (1.9%) | 2.50 |
| echo | Grizzly, + constants in program memory | 632 (1.9%) | 0 (0.0%) | 2.43 |
| echo | Grizzly, + traps keep only number and line | 386 (1.2%) | 3 (0.1%) | 1.48 |
| echo | Grizzly, + 16-bit usize | 334 (1.0%) | 3 (0.1%) | 1.28 |
