# Apêndice A: palavras e tipos

## Palavras da linguagem

Estas palavras têm significado próprio, e não podem ser usadas como nome de variável, função ou tipo.

### Declarações

| Palavra | Para que serve | Capítulo |
| --- | --- | --- |
| `import`, `as` | Trazer um módulo, com outro nome se preciso | 14 |
| `pub` | Tornar um item visível fora do módulo | 14 |
| `const` | Declarar uma constante, ou uma referência só de leitura | 4 e 6 |
| `struct` | Declarar um tipo com campos | 8 |
| `enum` | Declarar um tipo com variantes | 10 |
| `type` | Declarar um tipo com faixa | 12 |
| `interface` | Declarar o que um tipo precisa oferecer | 18 |
| `extend` | Dar uma interface a um tipo que já existe | 18 |
| `pool` | Declarar um pool, num módulo ou numa struct | 24 |
| `fn` | Escrever o tipo de uma função | 22 |
| `ref` | Declarar uma referência, ou uma `ref struct` | 6 e 14 |
| `dyn` | Usar uma interface sem molde | 18 |
| `where` | Exigir algo dos argumentos de uma função, ou dos parâmetros de um molde | 12 e 18 |
| `from` | Dizer de onde vem uma referência devolvida. Depois do nome de um tipo e de um ponto, é a conversão de um número, como em `Baud.from(9600)` | 10 e 18 |
| `unsafe` | Marcar uma operação que o compilador não confere | 30 |

### Controle

| Palavra | Para que serve | Capítulo |
| --- | --- | --- |
| `if`, `else` | Decidir | 4 |
| `while` | Repetir enquanto uma condição vale | 4 |
| `for`, `in`, `by`, `rev` | Percorrer uma faixa ou uma coleção, com passo ou de trás para a frente. `in` também pergunta se um valor está numa faixa | 4 |
| `break`, `continue` | Sair de um laço, ou pular para a próxima volta | 4 |
| `return` | Devolver um valor | 4 |
| `switch`, `case`, `default` | Escolher entre casos | 10 |
| `select` | Esperar por várias coisas ao mesmo tempo | 26 |
| `try` | Repassar um erro a quem chamou | 12 |
| `defer` | Deixar algo para o fim do bloco | 12 |

### Valores e padrões

| Palavra | Para que serve | Capítulo |
| --- | --- | --- |
| `true`, `false` | Os dois valores de `bool` | 4 |
| `none`, `some` | Um opcional vazio, ou com valor | 10 |
| `ok`, `err` | Um resultado que deu certo, ou um erro | 12 |
| `is` | Perguntar por um padrão, ou por uma interface | 10 e 32 |
| `Self` | O tipo dentro do qual se está | 8 |
| `void` | A ausência de valor | 4 |
| `auto` | Pedir ao compilador um tipo ou um tamanho que ele sabe deduzir | 4, 16 e 22 |

## Funções que fazem parte da linguagem

| Função | Para que serve | Capítulo |
| --- | --- | --- |
| `assert(condição)` | Afirmar algo, num teste ou na compilação | 20 e 32 |
| `panic(texto)` | Parar o programa com um trap | 12 |
| `wrap(conta)` | Fazer uma conta que dá a volta | 4 |
| `sat(conta)` | Fazer uma conta que para no limite | 4 |
| `checked(conta)` | Fazer uma conta que devolve um opcional | 11 |

## Tipos básicos

| Tipo | O que guarda |
| --- | --- |
| `bool` | `true` ou `false` |
| `i8`, `i16`, `i32`, `i64` | Inteiros com sinal |
| `u8`, `u16`, `u32`, `u64` | Inteiros sem sinal |
| `usize` | Um tamanho ou uma posição |
| `f32`, `f64` | Números com parte fracionária |
| `rune` | Uma letra do Unicode |
| `str` | Um texto, visto por referência |

## Formas de tipo

| Forma | O que é | Capítulo |
| --- | --- | --- |
| `T[N]` | Um array de `N` valores | 4 |
| `T[]` | Um slice | 5 |
| `T?` | Um opcional | 10 |
| `T!E` | Um valor ou um erro | 12 |
| `ref T`, `const ref T` | Uma referência para escrita, ou só para leitura | 6 |
| `R fn(A)` | Uma função | 22 |
| `Nome<T, N>` | Um molde com os parâmetros preenchidos | 17 |
| `ref dyn Interface` | Uma referência para qualquer tipo que declare a interface | 18 |

## Constantes de todo tipo

| Constante | O que é | Capítulo |
| --- | --- | --- |
| `T.min`, `T.max` | O menor e o maior valor, nos tipos numéricos | 4 |
| `T.size`, `T.align` | O tamanho e o alinhamento, em bytes | 30 |
| `T.name`, `T.kind` | O nome e a espécie do tipo | 32 |
| `T.fields`, `T.variants` | Os campos de uma struct, as variantes de um enum | 32 |
