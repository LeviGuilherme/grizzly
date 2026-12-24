# Apêndice B: operadores e símbolos

## Operadores

| Operador | Significado | Capítulo |
| --- | --- | --- |
| `+` `-` `*` | Soma, subtração, multiplicação | 4 |
| `/` `%` | Divisão e resto | 4 |
| `==` `!=` | Igual, diferente; entre textos, comparam as letras | 4, 16 |
| `<` `<=` `>` `>=` | Comparações de ordem, também entre textos | 4, 16 |
| `&&` `\|\|` `!` | E, ou, não, entre valores `bool` | 4 |
| `&` `\|` `^` `~` | E, ou, ou exclusivo e inversão, bit a bit | 4 |
| `<<` `>>` | Deslocamento de bits | 4 |
| `=` | Atribuição | 4 |
| `+=` e os demais | Conta e atribuição juntas | 4 |

Não existem `++` nem `--`. Uma atribuição não é uma expressão, e não pode aparecer dentro de uma condição.

## Ordem de aplicação

Os de cima são aplicados antes. Operadores da mesma linha são aplicados da esquerda para a direita.

| Ordem | Operadores |
| --- | --- |
| 1 | `-x` `!x` `~x` |
| 2 | `*` `/` `%` |
| 3 | `+` `-` |
| 4 | `<<` `>>` `&` `^` `\|` |
| 5 | `==` `!=` `<` `<=` `>` `>=` |
| 6 | `&&` |
| 7 | `\|\|` |

Pedem parênteses: operadores de bits diferentes entre si, um operador de bits com um aritmético, `&&` com `\|\|`, e duas comparações seguidas.

## Símbolos

| Símbolo | Onde aparece | Significado | Capítulo |
| --- | --- | --- | --- |
| `&x` | Numa chamada | Entrega `x` para ser alterado | 5 |
| `a..b` | Num `for` ou numa posição | A faixa de `a` até antes de `b` | 4 |
| `x[i]` | Depois de um array, slice ou pool | O valor daquela posição ou daquele handle | 4 e 24 |
| `x[a..b]` | Depois de um array, slice ou texto | Um pedaço, de `a` até antes de `b`. Num `str`, não pode partir uma letra | 6 |
| `x.campo` | Depois de um valor | Um campo ou um método | 8 |
| `T(x)` | Com o nome de um tipo | Conversão conferida | 4 |
| `{}` | Numa declaração | O valor zero do tipo | 8 |
| `{ .campo = valor }` | Numa declaração | Um valor de struct, campo a campo | 8 |
| `.nome = valor` | Numa chamada | Um argumento com nome | 8 |
| `x => expressão` | Onde se espera uma função | Uma closure | 22 |
| `[a, b] x => expressão` | Onde se guarda uma função | Uma closure que copia `a` e `b` | 22 |
| `T?` | Num tipo | Opcional | 10 |
| `T!E` | Num tipo | Valor ou erro | 12 |
| `<T>` | Depois de um nome | Parâmetros de um molde | 17 |
| `T: Interface` | Num molde ou numa struct | O tipo declara a interface | 18 |
| `@nome` | Antes de uma declaração | Um atributo, do Apêndice D | 30 |
| `//` | Em qualquer lugar | Comentário até o fim da linha | 4 |
| `///` | Antes de um item | Documentação | 33 |
| `_` | No lugar de um nome | Um valor que não será usado | 7 |
