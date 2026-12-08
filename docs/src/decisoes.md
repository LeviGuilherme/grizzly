# Decisões a confirmar

Oito pontos foram decididos ao detalhar a etapa 1 e ainda esperam confirmação. Os requisitos e os testes da etapa 1 já os assumem.

| Nº | Decisão |
| --- | --- |
| D1 | Operadores bit a bit (`&`, `^`, `<<`, `>>` e "ou" bit a bit) têm precedência maior que comparações |
| D2 | Atribuição é instrução, não expressão |
| D3 | Não existem `++` nem `--` |
| D4 | Laços: `while (cond)`, `for (i in a..b)`, `for (i in a..b by k)` e `for (i in rev a..b)` |
| D5 | Literal inteiro assume o tipo exigido pelo contexto; sem contexto, é `i32` |
| D6 | Índice de array é `usize`; arrays têm o campo `.len` |
| D7 | `import a.b;` torna o módulo acessível pelo último segmento: `b.nome` |
| D8 | Campos de uma struct `pub` são públicos |

## O que substitui cada construção do C

| Em C | Em Grizzly | Por quê |
| --- | --- | --- |
| `for (int i = 0; i < n; i++)` | `for (i in 0..n)` | A variável não muda no corpo e o compilador conhece a faixa, o que elimina checagens de índice |
| `for (i = 0; i < n; i += 2)` | `for (i in 0..n by 2)` | Mesmo motivo |
| `for (i = n - 1; i >= 0; i--)` | `for (i in rev 0..n)` | Em C, esse laço com tipo sem sinal nunca termina |
| `for` com várias variáveis | `while (cond) { ... }` | Fica explícito |
| `i++`, `++i` | `i += 1` | Some a diferença entre pré e pós-incremento |
| `a = b = 0;` | `a = 0; b = 0;` | Atribuição não tem valor |
| `if (x = 1)` | Erro de compilação | Só `==` é aceito numa condição |
| `(a & 1) == 0` | `a & 1 == 0` | Os parênteses deixam de ser necessários |

O intervalo `a..b` é semiaberto: inclui `a` e exclui `b`. `rev a..b` percorre de `b - 1` até `a`.

## Alternativa em avaliação

Aceitar `i++;` apenas como instrução isolada, sem valor. Não compromete a segurança, mas cria duas formas de escrever a mesma coisa.
