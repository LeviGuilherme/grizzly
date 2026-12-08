# Feature Specification: Núcleo do compilador

**Feature Branch**: `001-nucleo`
**Created**: 2026-12-08
**Status**: Draft
**Input**: Etapa 1 do roteiro de `docs/src/`: analisador, tipos primitivos, structs, arrays fixos, funções, módulos e emissão de C com `#line`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Compilar e executar um programa (Priority: P1)

Quem programa escreve um arquivo Grizzly com funções, variáveis, expressões e controle de fluxo, compila e executa. O resultado é o que o fonte descreve.

**Why this priority**: sem isso não existe linguagem. É a menor fatia que entrega valor.

**Independent Test**: `tests/etapa-1/pass/p01` a `p04` e `p09` passam.

**Acceptance Scenarios**:

1. **Given** um arquivo com `i32 main() { return 42; }`, **When** é compilado e executado, **Then** o processo termina com código 42.
2. **Given** um programa que usa uma função declarada mais abaixo no arquivo, **When** é compilado, **Then** compila sem erro.
3. **Given** a expressão `a & 1 == 0`, **When** é avaliada, **Then** vale `(a & 1) == 0`.

---

### User Story 2 - Erros claros em programas inválidos (Priority: P1)

Quem programa comete um erro (nome não declarado, tipos incompatíveis, falta de chaves) e recebe uma mensagem com código, arquivo, linha e coluna do fonte Grizzly. O compilador C nunca é chamado para um programa inválido.

**Why this priority**: a proposta da linguagem é recusar programas errados na compilação.

**Independent Test**: todos os casos de `tests/etapa-1/fail/` passam.

**Acceptance Scenarios**:

1. **Given** um programa que usa uma variável não declarada, **When** é compilado, **Then** o compilador sai com código 1 e reporta `E0101` na linha do uso.
2. **Given** um programa com dois erros independentes, **When** é compilado, **Then** os dois são reportados na mesma execução.
3. **Given** `if (x = 1)`, **When** é compilado, **Then** é erro de sintaxe.

---

### User Story 3 - Dados compostos: structs, arrays e conversões (Priority: P2)

Quem programa define structs, usa arrays de tamanho fixo e converte entre tipos inteiros. Acessos fora dos limites e conversões que não cabem nunca corrompem memória: são erro de compilação ou trap.

**Why this priority**: sem dados compostos não se escreve programa útil, mas depende da US1.

**Independent Test**: `pass/p05` a `p07`, `trap/t01` e `t02` passam.

**Acceptance Scenarios**:

1. **Given** uma struct passada a uma função que a modifica, **When** a função retorna, **Then** o original não mudou.
2. **Given** um índice constante fora dos limites, **When** é compilado, **Then** `E0401`.
3. **Given** um índice variável fora dos limites, **When** é executado, **Then** trap `bounds` com código de saída 101.

---

### User Story 4 - Programa em vários módulos (Priority: P2)

Quem programa divide o código em arquivos, importa módulos e controla a visibilidade com `pub`.

**Why this priority**: necessário para programas reais e base da compilação paralela.

**Independent Test**: `pass/p08_modules/`, `fail/f13_private/` e `fail/f16` passam.

**Acceptance Scenarios**:

1. **Given** `import geom.vec;`, **When** o programa usa `vec.norm2(v)`, **Then** compila e executa.
2. **Given** uma função sem `pub` em outro módulo, **When** é chamada de fora, **Then** `E0302`.

---

### User Story 5 - Depurar no fonte Grizzly (Priority: P3)

Quem programa coloca um ponto de parada numa linha do fonte Grizzly e o depurador para ali. O C gerado é legível e compila sem avisos.

**Why this priority**: qualidade de uso; não bloqueia as demais.

**Independent Test**: todo caso de `pass/` compila com `-Wall -Wextra -Werror`; verificação manual com `gdb`.

**Acceptance Scenarios**:

1. **Given** um programa compilado com informação de depuração, **When** se põe um ponto de parada em `arquivo.grz:10`, **Then** a execução para nessa linha.

---

### Edge Cases

- Importações circulares entre módulos são permitidas.
- Divisão inteira por zero gera trap `div`.
- Deslocamento com contagem maior ou igual à largura do tipo não pode gerar comportamento indefinido no C.
- Variável declarada e não usada não pode gerar aviso no compilador C.
- Função `void` não precisa de `return`.

## Clarifications

### Session 2026-12-08

Pontos que `docs/src/` não fixava. Decisões a confirmar com o autor:

- D1. Operadores bit a bit (`&`, `|`, `^`, `<<`, `>>`) têm precedência maior que comparações.
- D2. Atribuição é instrução, não expressão.
- D3. Não existem `++` nem `--`. Usa-se `+= 1`.
- D4. Laços: `while (cond)`, `for (i in a..b)`, `for (i in a..b by k)` e `for (i in rev a..b)`. O intervalo é semiaberto. `rev a..b` percorre de `b - 1` até `a`. Não há `for (;;)` no estilo C.
- D5. Literal inteiro assume o tipo exigido pelo contexto. Sem contexto, é `i32`.
- D6. Índice de array é `usize`. Arrays têm o campo `.len`, de tipo `usize`.
- D7. `import a.b;` torna o módulo acessível pelo último segmento: `b.nome`.
- D8. Campos de uma struct `pub` são públicos.

## Requirements *(mandatory)*

### Functional Requirements

**Linha de comando**

- **FR-001**: `grizzly build <arquivo.grz | diretório> -o <saída>` MUST gerar C, chamar o compilador C e produzir um executável.
- **FR-002**: `grizzly emit-c <entrada>` MUST escrever o C gerado na saída padrão.
- **FR-003**: `grizzly check <entrada>` MUST verificar sem gerar C.
- **FR-004**: O código de saída MUST ser 0 em sucesso e 1 quando há erro de compilação.
- **FR-005**: Quando a entrada é um diretório, o ponto de entrada MUST ser `main.grz`.
- **FR-060**: `grz` MUST ser um alias de `grizzly`, com os mesmos comandos e o mesmo comportamento.

**Léxico**

- **FR-006**: Comentários `//` e `/* */`.
- **FR-007**: Inteiros decimais, hexadecimais (`0x`) e binários (`0b`), com `_` como separador.
- **FR-008**: Literais de caractere (`'a'`, `'\n'`, `'\0'`, `'\\'`, `'\''`) MUST ter tipo `u8`.
- **FR-009**: `true` e `false`.
- **FR-010**: Caractere ou literal inválido MUST gerar `E0001`.

**Tipos**

- **FR-011**: Primitivos `i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 bool`, e `void` como retorno.
- **FR-012**: Arrays de tamanho fixo `T[N]`, com `N` constante inteira positiva.
- **FR-013**: Structs com campos de qualquer tipo desta feature, inclusive outras structs e arrays.
- **FR-014**: Tipo desconhecido MUST gerar `E0103`.

**Variáveis e constantes**

- **FR-015**: `T x = expr;` e `auto x = expr;`.
- **FR-016**: Variável local sem inicializador MUST gerar `E0209`.
- **FR-017**: `const T NOME = expr;` no módulo ou local. Atribuir a `const` MUST gerar `E0208`.
- **FR-018**: Nome não declarado MUST gerar `E0101`. Nome duplicado no mesmo escopo MUST gerar `E0102`.
- **FR-019**: `{}` inicializa com zeros. Structs aceitam `{ a, b }` e `{ .campo = valor }`. Arrays aceitam `{ a, b, c }` com exatamente `N` elementos.

**Expressões**

- **FR-020**: Aritmética `+ - * / %`, comparação `== != < <= > >=`, lógica `&& || !`, bit a bit `& | ^ ~ << >>`.
- **FR-021**: Precedência do C, com a exceção D1.
- **FR-022**: Atribuições compostas `+= -= *= /= %= &= |= ^= <<= >>=`.
- **FR-023**: Os operandos de um operador binário MUST ter o mesmo tipo depois do alargamento implícito. Caso contrário, `E0201`.
- **FR-024**: Alargamento implícito só quando todo valor da origem cabe no destino.
- **FR-025**: Estreitamento implícito MUST gerar `E0202`.
- **FR-026**: Misturar inteiro com sinal e sem sinal, sem que um caiba no outro, MUST gerar `E0203`.
- **FR-027**: `T(expr)` converte com checagem. Se o valor não couber, trap `convert`.
- **FR-028**: `T.wrap(expr)` converte truncando.
- **FR-029**: Divisão inteira por zero MUST gerar trap `div`.

**Controle de fluxo**

- **FR-030**: `if`, `else if`, `else`, `while`, as três formas de `for` de D4, `break`, `continue`, `return`.
- **FR-031**: Corpo sem chaves MUST gerar `E0003`.
- **FR-032**: Condição que não é `bool` MUST gerar `E0204`.
- **FR-033**: A variável do `for` tem o tipo comum dos limites e não pode ser atribuída no corpo. O passo de `by` MUST ser constante inteira positiva.

**Funções**

- **FR-034**: Definição `T nome(T1 a, T2 b) { ... }`, em qualquer ordem no módulo.
- **FR-035**: Recursão direta e mútua.
- **FR-036**: Número ou tipo de argumentos errado MUST gerar `E0205`.
- **FR-037**: Função não `void` que não retorna em todos os caminhos MUST gerar `E0206`, na linha da declaração.
- **FR-038**: Parâmetros são variáveis locais mutáveis, cópias dos argumentos.
- **FR-039**: O programa começa em `i32 main()`. O valor retornado é o código de saída do processo.
- **FR-040**: Funções embutidas: `print_i64(i64)` escreve o número em decimal e uma quebra de linha; `print_char(u8)` escreve um byte.

**Structs e arrays**

- **FR-041**: Acesso a campo com `.`, em qualquer profundidade. Campo inexistente MUST gerar `E0207`.
- **FR-042**: Atribuição e passagem de struct ou array MUST copiar o valor inteiro.
- **FR-043**: Índice constante fora dos limites MUST gerar `E0401`.
- **FR-044**: Índice variável fora dos limites MUST gerar trap `bounds`.

**Módulos**

- **FR-045**: Cada arquivo é um módulo. `import a.b;` carrega `a/b.grz`, relativo ao diretório do ponto de entrada.
- **FR-046**: Só declarações `pub` são visíveis de fora. Acesso a símbolo privado MUST gerar `E0302`.
- **FR-047**: Módulo não encontrado MUST gerar `E0301`.
- **FR-048**: Importações circulares MUST ser aceitas.

**C gerado**

- **FR-049**: C11 válido, sem erros e sem avisos com `cc -std=c11 -Wall -Wextra`.
- **FR-050**: Um arquivo `.c` por módulo, mais um cabeçalho interno.
- **FR-051**: Diretivas `#line` apontam cada instrução para o arquivo e a linha do fonte Grizzly.
- **FR-052**: Nomes legíveis: função `f` do módulo `geom.vec` vira `geom_vec_f`. Variáveis locais mantêm o nome.
- **FR-053**: Nenhum comportamento indefinido alcançável por código Grizzly. O emissor MUST seguir o perfil de emissão de `docs/src/`:
  - só tipos inteiros de largura fixa, com conversões explícitas em toda operação;
  - aritmética com sinal feita em tipos sem sinal;
  - divisor zero e o menor valor dividido por -1 checados antes da divisão;
  - contagem de deslocamento checada, e valor deslocado sempre sem sinal;
  - toda subexpressão com efeito em variável temporária própria;
  - reinterpretação de dados só por `memcpy`;
  - faixa checada antes de converter ponto flutuante em inteiro;
  - toda variável inicializada na declaração;
  - sem arrays de tamanho variável, `alloca`, `goto` ou identificadores reservados.
- **FR-061**: Operandos e argumentos MUST ser avaliados da esquerda para a direita.
- **FR-062**: O menor valor de um inteiro com sinal dividido por -1 MUST gerar trap `div`.

**Diagnósticos e traps**

- **FR-054**: Formato `arquivo:linha:coluna: error[E0000]: mensagem`.
- **FR-055**: Erros independentes MUST ser reportados numa só execução.
- **FR-056**: Nenhum programa aceito provoca erro no compilador C.
- **FR-057**: Um trap escreve `trap: <tipo> at arquivo:linha` na saída de erro e termina com código 101. Tipos: `bounds`, `convert`, `div`.

**Estrutura para paralelismo**

- **FR-058**: Quatro fases separadas: leitura por arquivo, coleta de assinaturas, checagem de corpos, emissão.
- **FR-059**: A checagem do corpo de uma função recebe só as assinaturas do programa, em estrutura imutável.

### Códigos de erro

| Código | Significado |
| --- | --- |
| E0001 | Caractere ou literal inválido |
| E0002 | Erro de sintaxe |
| E0003 | Corpo sem chaves |
| E0101 | Nome não declarado |
| E0102 | Nome duplicado |
| E0103 | Tipo desconhecido |
| E0201 | Tipos incompatíveis |
| E0202 | Estreitamento implícito |
| E0203 | Mistura de inteiro com e sem sinal |
| E0204 | Condição não booleana |
| E0205 | Argumentos errados na chamada |
| E0206 | Falta `return` |
| E0207 | Campo inexistente |
| E0208 | Atribuição a constante |
| E0209 | Variável sem inicializador |
| E0301 | Módulo não encontrado |
| E0302 | Símbolo privado |
| E0401 | Índice constante fora dos limites |

### Key Entities

- **Módulo**: um arquivo `.grz`, com declarações públicas e privadas.
- **Assinatura**: tipo de uma função, struct ou constante, visível a outros módulos e funções.
- **Diagnóstico**: código, posição no fonte e mensagem.
- **Trap**: falha em execução detectada pelo código gerado.

### Fora de escopo

Slices, `str`, `T?`, `T!E`, `enum`, `switch`, overflow com trap, `+%` (etapa 2). Moves, `in`, `inout`, `drop` (etapa 3). Views (etapa 4). `unsafe`, ponteiros, MMIO (etapa 5). Generics, interfaces, pools (etapa 6). `comptime`, closures (etapa 7). Threads e corrotinas (etapas 8 e 9). Nesta feature todo valor é copiado na atribuição e na passagem de parâmetro.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Os 28 casos de `tests/etapa-1/` passam com `cargo test`.
- **SC-006**: Todo caso de `pass/` e de `trap/` roda sem nenhum relato quando o C gerado é compilado com `-fsanitize=address,undefined`.
- **SC-002**: Todo caso de `pass/` compila com `-std=c11 -Wall -Wextra -Werror`.
- **SC-003**: Nenhum caso de `fail/` chega a chamar o compilador C.
- **SC-004**: Um ponto de parada do `gdb` em linha do fonte Grizzly funciona.
- **SC-005**: `cargo clippy -- -D warnings` não reporta nada.
