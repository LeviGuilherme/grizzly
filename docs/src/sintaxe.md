# Sintaxe

A sintaxe mantém a aparência do C (tipo antes do nome, chaves, ponto e vírgula) e remove o que o C tem de irregular: declaradores em espiral, headers, pré-processador, `->` e `switch` com queda.

## De C para Grizzly

| Em C | Em Grizzly |
| --- | --- |
| `uint8_t buf[64];` | `u8[64] buf;` |
| `void f(const uint8_t *p, size_t n)` | `void f(in u8[] p)` |
| `int (*cb)(int)` | `fn(i32) i32 cb` |
| `p->x` | `p.x` |
| `typedef struct { ... } T;` | `struct T { ... }` |
| `#define N 64` | `const usize N = 64;` |
| `#include "uart.h"` | `import uart;` |
| `int f(T *out)` com código de erro | `T!Err f()` |
| `NULL` | `none`, só em tipos `T?` |

## Regras

- **Tipos lidos da esquerda para a direita.** `u8[64]` é array, `u8[]` é slice (ponteiro e tamanho), `u8*` é ponteiro cru e só existe em `unsafe`.
- **Tipos primitivos de tamanho fixo.** `i8` a `i64`, `u8` a `u64`, `usize`, `f32`, `f64`, `bool`. `str` é um `u8[]` em UTF-8.
- **Módulos.** `import` e `pub` substituem headers e protótipos. A ordem das declarações é livre.
- **Sem pré-processador.** Constantes são `const`, código condicional e geração de tabelas usam `comptime`.
- **Inferência local.** `auto x = f();`.
- **Parâmetros.** Por valor (cópia ou move), `in` (leitura compartilhada) ou `inout` (acesso exclusivo). A chamada marca o `inout` com `&`, para a mutação ficar visível.
- **Métodos sem bloco especial.** Uma função cujo primeiro parâmetro é o receptor pode ser chamada com ponto: `r.push(x)` equivale a `push(&r, x)`.
- **`switch` exaustivo, sem queda,** com padrões. `enum` pode carregar dados (união etiquetada).
- **Opcional e erro no tipo.** `T?` e `T!E`, com `is some`, `try` e `else`.
- **Aritmética.** Overflow é trap. `+%` soma com wrap e `+|` com saturação.
- **Conversões.** Alargar é implícito (`u8` para `u32`). Estreitar é explícito: `u8(x)` falha se não couber e `u8.wrap(x)` trunca.
- **`defer`** para limpeza no fim do escopo.
- **Chaves obrigatórias** em `if`, `while` e `for`.

## Exemplo

```c
struct Ring { u8[64] data; u8 head; u8 tail; }

bool push(inout Ring r, u8 x) {
    if (r.head -% r.tail == 64) { return false; }
    r.data[r.head & 63] = x;
    r.head +%= 1;
    return true;
}

void demo() {
    Ring r = {};
    r.push(42);              // o mesmo que push(&r, 42)
}
```

Laços, incremento e precedência de operadores têm decisões ainda a confirmar. Estão em [Decisões a confirmar](decisoes.md).
