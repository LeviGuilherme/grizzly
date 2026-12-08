# Exemplo completo: console serial

Este firmware recebe bytes por interrupção, monta linhas, separa os argumentos e despacha comandos. O único `unsafe` é a declaração do periférico.

```c
import core;

unsafe device UART1 at 0x4001_3800 {
    mmio<u32> sr;
    mmio<u32> dr;
}

// ---- recepção por interrupção ----

struct Ring { u8[64] data; u8 head; u8 tail; }

irq_shared Ring rx;

interrupt(USART1) void on_rx() {
    critical (rx) |inout r| {
        r.data[r.head & 63] = u8.wrap(UART1.dr.read());
        r.head +%= 1;
    }
}

u8? rx_pop() {
    critical (rx) |inout r| {
        if (r.head == r.tail) { return none; }
        u8 x = r.data[r.tail & 63];
        r.tail +%= 1;
        return x;
    }
}

// ---- separação de argumentos ----

view struct Args { str[8] items; u8 count; }

Args split(in str line) {
    Args a = {};
    usize i = 0;
    while (a.count < 8) {
        while (i < line.len && line[i] == ' ') { i += 1; }
        if (i == line.len) { break; }
        usize start = i;
        while (i < line.len && line[i] != ' ') { i += 1; }
        a.items[a.count] = line[start..i];
        a.count += 1;
    }
    return a;
}

// ---- comandos ----

struct Command { str name; fn(in Args) void run; }

const Command[] commands = {
    { "led",  cmd_led  },
    { "temp", cmd_temp },
};

void cmd_led(in Args a) {
    if (a.count < 2) { print("uso: led on|off\n"); return; }
    led_set(a.items[1] == "on");
}

void handle(in str line) {
    Args a = split(line);
    if (a.count == 0) { return; }
    for (cmd in commands) {
        if (cmd.name == a.items[0]) { cmd.run(a); return; }
    }
    print("comando desconhecido\n");
}

// ---- laço principal ----

void main() {
    u8[80] line = {};
    usize n = 0;
    while (true) {
        if (rx_pop() is some ch) {
            if (ch == '\n') {
                handle(line[0..n]);
                n = 0;
            } else if (n < line.len) {
                line[n] = ch;
                n += 1;
            }
        } else {
            wait_for_interrupt();
        }
    }
}
```

## O que o compilador garante neste código

- `rx` só é tocado dentro de `critical`, então a interrupção e o laço principal não colidem.
- `Args` não sobrevive à linha de onde saiu, e `line` não pode ser alterada enquanto `handle` usa os argumentos.
- Nenhum índice gera checagem em execução, exceto o fatiamento `line[start..i]` se a análise de faixas não o provar: máscaras e condições cobrem os demais.
- `Command.name` é uma view em struct comum, aceita porque os literais são dados estáticos.
