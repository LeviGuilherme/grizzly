# Apêndice F: vindo do C

Este apêndice é para quem tem código C e quer levá-lo para Grizzly. Ele tem quatro partes: o caminho recomendado, a tradução de cada construção, o que não tem tradução direta e pede uma decisão, e um exemplo do começo ao fim.

## Um módulo de cada vez

Não reescreva tudo. Grizzly gera C e conversa com C nos dois sentidos, e por isso um projeto pode ser metade de cada um pelo tempo que for preciso. O caminho que dá certo é este:

| Passo | O que fazer | Onde está explicado |
| --- | --- | --- |
| 1 | Crie um pacote Grizzly dentro do projeto, e liste os arquivos C em `c_sources`. O projeto compila como antes, agora pelo comando `grizzly` | Capítulo 30 |
| 2 | Escolha um módulo. O melhor candidato é pequeno, tem poucas dependências e costuma dar defeito: um analisador de mensagens, uma fila, um cálculo de verificação | |
| 3 | Escreva o módulo em Grizzly, com testes. Os casos que você já conhecia de cabeça viram funções `@test` | Capítulo 20 |
| 4 | Ofereça as funções ao resto do projeto com `@export`, com os mesmos nomes de antes. O código C que as chamava não muda | Capítulo 30 |
| 5 | Apague o arquivo C antigo, e repita com o módulo seguinte | |

Para o que o módulo novo precisa chamar em C, use `import c` com o cabeçalho que já existe. Um arquivo `.bind.toml` descreve uma vez o que o cabeçalho não diz, e as chamadas ficam sem `unsafe`.

Se o projeto precisa continuar compilando sem o comando `grizzly`, o caminho inverso também existe: `grizzly build --lib` gera uma biblioteca e um cabeçalho, que entram no Makefile como qualquer outra. O passo 1 fica para depois, e os outros são os mesmos.

A ordem que costuma funcionar é de fora para dentro: primeiro o que recebe dados de fora, como analisadores e protocolos, que é onde um buffer estourado vira uma falha de segurança. Por último os drivers, que têm mais `unsafe` e ganham menos.

## A tradução

A maior parte do C tem uma forma equivalente, e muitas vezes igual.

### Tipos e valores

| Em C | Em Grizzly | Observação |
| --- | --- | --- |
| `uint8_t`, `int32_t`, `size_t` | `u8`, `i32`, `usize` | O tamanho está no nome |
| `int`, `long`, `char` | `i32`, `i64`, `u8` | Escolha o tamanho. Os tipos do C existem como `c.int` e `c.long`, só para chamar C |
| `float`, `double` | `f32`, `f64` | |
| `int x;` | `i32 x = 0;` | Toda variável nasce com valor |
| `const int MAX = 10;` e `#define MAX 10` | `const i32 MAX = 10;` | |
| `(uint8_t)x` | `u8(x)`, `u8.wrap(x)` ou `u8.sat(x)` | Você escolhe o que acontece quando não cabe |
| `int a[8];` | `i32[8] a = {};` | O tamanho faz parte do tipo, antes do nome |
| `sizeof(T)` | `T.size` | |
| `typedef` | `type` | |
| `struct point p = { .x = 1 };` | `Point p = { .x = 1 };` | Sem a palavra `struct` no uso |
| `enum` | `enum` | Os nomes ficam dentro do tipo: `Color.Red` |
| `char *s` e `"texto"` | `str` | Um `str` sabe o seu tamanho, não termina em zero e é sempre UTF-8 válido |
| `char32_t` | `rune` | Sempre uma letra que existe: `'ã'` |
| `const char *` com bytes quaisquer | `const u8[]` | `str.from_utf8(bytes)` confere se são texto |
| `strcmp(a, b) == 0`, `strcmp(a, b) < 0` | `a == b`, `a < b` | |
| `strstr(s, x)`, `strchr(s, ',')` | `s.find(x)`, `s.find(",")` | A posição, ou `none` |
| `strncmp(s, "ler ", 4) == 0` | `s.starts_with("ler ")` | `s.strip_prefix("ler ")` dá o resto |
| `strtok(s, ",")` | `s.split(",")` | Não altera o texto, e entrega as partes vazias |
| `isdigit(c)`, `isalpha(c)` | `c.is_digit_ascii()`, `c.is_letter_ascii()` | Sem `_ascii`, valem para qualquer idioma |
| `s[n] = 0;` para cortar um texto | `s.fit(n)` | Não parte uma letra acentuada |
| `bool`, com `stdbool.h` | `bool` | Um número não serve de condição: escreva `n != 0` |

### Comandos

| Em C | Em Grizzly | Observação |
| --- | --- | --- |
| `for (int i = 0; i < n; i++)` | `for (i in 0..n)` | |
| `for (int i = n - 1; i >= 0; i--)` | `for (i in rev 0..n)` | |
| `for (i = 0; i < n; i += 2)` | `for (i in 0..n by 2)` | |
| Percorrer um array com índice | `for (item in items)` | |
| `i++` | `i += 1` | |
| `while`, `if`, `break`, `continue`, `return` | Iguais | As chaves são obrigatórias |
| `switch` com `break` em cada caso | `switch` sem `break` | Um caso nunca cai no seguinte, e nenhum caso pode faltar |
| `x = a ? b : c;` | `if` e `else` comuns | Não há forma curta |
| `int (*f)(int)` | `i32 fn(i32)` | O nome da variável vem depois do tipo |
| Um ponteiro para função com um `void *ctx` | Uma closure | Ela leva as variáveis que usa |
| `printf("%d\n", n)` | `io.println("{n}")` | O tipo vem do valor, e não do formato |

### Organização

| Em C | Em Grizzly | Observação |
| --- | --- | --- |
| Um `.h` e um `.c` | Um arquivo `.grz` | Não há cabeçalhos nem declarações repetidas |
| `#include "x.h"` | `import x;` | Os nomes são usados como `x.nome` |
| Funções declaradas antes de usar, com `main` no fim | `main` logo depois dos `import` e das constantes | A ordem é livre, e a convenção é ler do geral para o detalhe. Capítulo 2 |
| `static`, numa função ou variável global | Nada | Tudo é privado do arquivo, a não ser o que leva `pub` |
| Uma função declarada no cabeçalho | `pub` | |
| Makefile ou CMake | `grizzly.toml` | |
| `int main(int argc, char **argv)` | `void main(const str[] args)` | `args.len()` no lugar de `argc`. O nome do programa não está na lista: `argv[1]` é `args[0]` |
| `#ifdef` | `if` com condição constante | Os dois lados são conferidos, e um só entra no programa. Capítulo 32 |

## O que pede uma decisão

Aqui não há tradução linha por linha. Cada linha desta tabela é uma pergunta que o C deixava sem resposta, e que Grizzly pede que você responda.

| Em C | A pergunta | Em Grizzly | Capítulo |
| --- | --- | --- | --- |
| Um ponteiro como parâmetro, `T *p` | É para ler ou para alterar? | `const ref T` ou `ref T` | 6 |
| Um ponteiro e um tamanho, `T *p, size_t n` | | Um slice, `T[]` ou `const T[]`, que leva o tamanho junto | 6 |
| Um ponteiro que pode ser `NULL` | Pode mesmo faltar? | `T?`, que o compilador obriga a conferir | 10 |
| Um ponteiro guardado numa struct | Quem é o dono do que ele aponta? | O valor dentro da struct, ou um handle para um pool | 24 |
| Uma lista encadeada, uma árvore, um grafo | | Um pool, com handles no lugar dos ponteiros | 24 |
| `malloc` e `free` | Quanta memória há, e quem a devolve? | Uma coleção com capacidade fixa, ou uma arena, ou `mem.heap`. O dono devolve sozinho | 16 |
| Devolver `-1` e consultar `errno` | Quais são os erros possíveis? | `T!E`, com `try` | 12 |
| `goto cleanup;` | | `defer`, ou um tipo com `Drop` | 12 e 24 |
| `union` com um campo que diz o que há dentro | | `enum` com dados, e `switch` | 10 |
| Ponteiro de função | | Um tipo `fn`, ou uma interface | 22 e 18 |
| Ponteiro de função com `void *contexto` | | Uma closure | 22 |
| `void *` para servir a qualquer tipo | | Um molde, `<T>` | 18 |
| Macro com parâmetros | | Uma função, ou um molde quando serve a vários tipos | 4 e 18 |
| Macro que calcula uma tabela | | Uma função que roda na compilação | 32 |
| Campos de bits | | `@as` e `@bits`, com posição fixa | 30 |
| `volatile`, para um registrador | | `Reg<T>` | 29 |
| Uma variável global alterada por todos | Quem pode alterar? | Um valor da `main` passado por referência, ou um pool | 28 |
| Threads com uma trava ao lado dos dados | | `Mutex<T>`, com os dados dentro da trava, ou um canal | 26 |
| Uma variável dividida com uma interrupção | | `Critical<T>` ou `Atomic<T>` | 30 |

A linha que mais custa é a dos ponteiros guardados. Em C, uma struct aponta para outra sem dizer quem é dona de quem, e o programa funciona enquanto todos se lembram. Antes de traduzir, desenhe quem é dono de cada dado. O Capítulo 28 tem as formas habituais, e quase sempre a resposta é uma de três: o valor mora dentro do dono, ou mora num pool e é citado por handle, ou é enviado por um canal.

Três coisas não existem, de propósito: a aritmética de ponteiros fora de `unsafe`, as funções com número variável de argumentos e o `goto`.

## Um exemplo

Uma função pequena, como as que existem em todo firmware. Ela calcula a média de um conjunto de leituras:

```c
#include <stdint.h>
#include <stddef.h>

int average(const uint16_t *samples, size_t count, uint16_t *result) {
    if (samples == NULL || count == 0) {
        return -1;
    }
    uint16_t sum = 0;
    for (size_t i = 0; i < count; i++) {
        sum += samples[i];
    }
    *result = sum / count;
    return 0;
}
```

Ela tem um defeito, e talvez você não o tenha visto: `sum` é um `uint16_t`, e com leituras altas a soma dá a volta em silêncio. A média sai errada, sem aviso nenhum.

A tradução, passo a passo:

| No C | A decisão | No Grizzly |
| --- | --- | --- |
| `samples` e `count` | Formam um buffer só para leitura | `const u16[] samples` |
| `samples == NULL` | Um slice sempre existe | A conferência some |
| O resultado por ponteiro, e `-1` quando não há leituras | A média pode faltar | Devolver `u16?` |
| O laço com índice | | `for (sample in samples)` |

```c,grizzly
pub u16? average(const u16[] samples) {
    if (samples.len() == 0) {
        return none;
    }
    u16 sum = 0;
    for (sample in samples) {
        sum += sample;
    }
    return u16(sum / u16(samples.len()));
}
```

A função ficou menor, e quem a chama é obrigado a tratar o caso sem leituras. O defeito da soma foi traduzido junto, de propósito. Veja o que acontece no primeiro teste com valores altos:

```c,grizzly
@test
void averages_high_readings() {
    u16[3] samples = { 40_000, 40_000, 40_000 };
    assert(average(samples) == 40_000);
}
```

```console
$ grizzly test
running 1 test
  average.averages_high_readings ... FAILED
    trap: overflow at average.grz:7
0 passed, 1 failed
```

O que em C era uma média errada no equipamento do cliente aqui é um trap na sua mesa, com o arquivo e a linha. O conserto é somar num tipo maior:

```c,grizzly
pub u16? average(const u16[] samples) {
    if (samples.len() == 0) {
        return none;
    }
    u32 sum = 0;
    for (sample in samples) {
        sum += sample;
    }
    return u16(sum / u32(samples.len()));
}
```

Isso costuma acontecer numa migração. Código C que roda há anos tem defeitos que nunca foram vistos, e a tradução os traz à tona. Trate cada trap novo como um achado.

## Cuidados

- **Traduza o comportamento, e não as linhas.** Um laço com ponteiro que avança vira um `for` sobre um slice. Tentar manter o ponteiro leva ao `unsafe`, e perde o que a migração veio buscar.
- **Não comece pelo `unsafe`.** Se a tradução de um módulo comum pede `unsafe`, a pergunta sobre o dono ainda não foi respondida.
- **Contas que davam a volta de propósito precisam dizer isso.** Somas de verificação, geradores de números e contadores de tempo usam `wrap(...)`. As outras contas passam a ser conferidas.
- **Um `char` não é um número pequeno.** Para letras do ASCII, `u8`. Para qualquer letra, `rune`. Para contas, o tipo do tamanho certo.
- **Mantenha os testes antigos rodando.** Enquanto o módulo é chamado pelo C com os mesmos nomes, os testes do projeto continuam valendo, e comparam o módulo novo com o antigo.
- **Use `grizzly check --unsafe` como medida.** O número de `unsafe` de um projeto migrado deve cair a cada módulo, e ficar concentrado nos drivers e na conversa com C.
