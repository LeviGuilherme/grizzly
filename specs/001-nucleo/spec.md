# Feature Specification: Núcleo do compilador

**Feature Branch**: `001-nucleo`
**Created**: 2026-12-08
**Status**: Draft
**Input**: Etapa 1 do roteiro (`specs/roteiro.md`), com a linguagem definida pelo livro em `docs/src/`: analisador, tipos primitivos, structs, arrays fixos, funções, módulos e emissão de C com `#line`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Compilar e executar um programa (Priority: P1)

Quem programa escreve um arquivo Grizzly com funções, variáveis, expressões e controle de fluxo, compila e executa. O resultado é o que o fonte descreve.

**Why this priority**: sem isso não existe linguagem. É a menor fatia que entrega valor.

**Independent Test**: `tests/etapa-1/pass/p01` a `p04`, `p09`, `p11` e `p12`, e `trap/t04` a `t06` passam.

**Acceptance Scenarios**:

1. **Given** um arquivo com `void main()` que chama `io.println("{}", 42)`, **When** é compilado e executado, **Then** a saída é `42` e o processo termina com código 0.
2. **Given** um programa que usa uma função declarada mais abaixo no arquivo, **When** é compilado, **Then** compila sem erro.
3. **Given** a expressão `a & 1 == 0`, **When** é avaliada, **Then** vale `(a & 1) == 0`.
4. **Given** a expressão `1 << bit + 1`, **When** é compilada, **Then** `E0004`, porque a mistura pede parênteses.
5. **Given** um `u8` que vale 107 e a conta `3 * n + 1`, **When** é executada, **Then** trap `overflow` com código de saída 101.
6. **Given** um `u8` que vale 250 e as contas `wrap(n + 10)` e `sat(n + 10)`, **When** são executadas, **Then** valem 4 e 255.

---

### User Story 2 - Erros claros em programas inválidos (Priority: P1)

Quem programa comete um erro (nome não declarado, tipos incompatíveis, falta de chaves) e recebe uma mensagem com código, arquivo, linha e coluna do fonte Grizzly. O compilador C nunca é chamado para um programa inválido.

**Why this priority**: a proposta da linguagem é recusar programas errados na compilação.

**Independent Test**: todos os casos de `tests/etapa-1/fail/` passam.

**Acceptance Scenarios**:

1. **Given** um programa que usa uma variável não declarada, **When** é compilado, **Then** o compilador sai com código 1 e reporta `E0101` na linha do uso.
2. **Given** um programa com dois erros independentes, **When** é compilado, **Then** os dois são reportados na mesma execução.
3. **Given** `if (x = 1)`, **When** é compilado, **Then** é erro de sintaxe.
4. **Given** `a < b == c`, **When** é compilado, **Then** `E0004`, porque as comparações não se encadeiam.

---

### User Story 3 - Dados compostos: structs, arrays e conversões (Priority: P2)

Quem programa define structs, usa arrays de tamanho fixo e converte entre tipos inteiros. Acessos fora dos limites e conversões que não cabem nunca corrompem memória: são erro de compilação ou trap.

**Why this priority**: sem dados compostos não se escreve programa útil, mas depende da US1.

**Independent Test**: `pass/p05` a `p07`, `trap/t01` a `t03` e `fail/f17` passam.

**Acceptance Scenarios**:

1. **Given** uma struct passada a uma função que a modifica, **When** a função retorna, **Then** o original não mudou.
2. **Given** um índice constante fora dos limites, **When** é compilado, **Then** `E0401`.
3. **Given** um índice variável fora dos limites, **When** é executado, **Then** trap `bounds` com código de saída 101.
4. **Given** `Point p = { 1, 2 };`, **When** é compilado, **Then** é erro de sintaxe, porque os campos são sempre dados pelo nome.

---

### User Story 4 - Programa em vários módulos (Priority: P2)

Quem programa divide o código em arquivos, importa módulos e controla a visibilidade com `pub`.

**Why this priority**: necessário para programas reais e base da compilação paralela.

**Independent Test**: `pass/p08_modules/`, `pass/p10_hyphen_name/`, `fail/f13_private/`, `fail/f16` e `fail/f19_private_field/` passam.

**Acceptance Scenarios**:

1. **Given** `import geom.vec;`, **When** o programa usa `vec.norm2(v)`, **Then** compila e executa.
2. **Given** uma função sem `pub` em outro módulo, **When** é chamada de fora, **Then** `E0302`.
3. **Given** um campo sem `pub` de uma struct de outro módulo, **When** é lido de fora, **Then** `E0303`.
4. **Given** o arquivo `unit-square.grz`, **When** é importado, **Then** o módulo se chama `unit_square`.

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
- Divisão inteira por zero gera trap `div`, também dentro de `wrap` e de `sat`.
- Subtrair além do zero num tipo sem sinal gera trap `overflow`.
- Uma função chamada dentro de `wrap(...)` continua com as regras normais.
- Deslocamento com contagem maior ou igual à largura do tipo gera trap `shift`.
- Variável declarada e não usada não pode gerar aviso no compilador C.
- Função `void` não precisa de `return`.
- A `main` não recebe argumentos nem devolve valor. Um programa que chega ao fim termina com código 0.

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

### Session 2026-12-09

O livro em `docs/src/` foi escrito depois desta especificação e passou a definir a linguagem. Onde os dois diferiam, vale o livro. O que mudou nesta feature:

- D1 a D7 estão confirmadas pelo livro (Capítulos 4 e 14).
- D8 foi substituída: um campo sem `pub` é privado ao módulo da struct, como qualquer outro item (Capítulo 14).
- D9. Três misturas de operadores pedem parênteses: operadores de bits diferentes entre si, operador de bits com aritmético, e `&&` com `||` (Capítulo 4).
- D10. O ponto de entrada é `void main()`, sem argumentos e sem valor devolvido (Capítulo 1).
- D11. A saída é feita pelo módulo `std.io`, com `io.print` e `io.println`, e `{}` ou `{nome}` no texto de formato (Capítulos 1 e 3). As funções `print_i64` e `print_char` deixam de existir.
- D12. Os campos de uma struct são sempre dados pelo nome. A forma `{ a, b }` só vale para arrays (Capítulo 8).
- D13. O nome de um arquivo usa hífen entre as palavras, e o nome do módulo usa sublinhado no lugar do hífen (Capítulo 2).
- D14. As mensagens seguem o formato do livro: `error[E0000]: mensagem`, depois ` --> arquivo:linha:coluna`, o trecho do fonte e as linhas `note:` e `help:` (Capítulo 4).
- D15. `grizzly run` compila e roda. `grizzly build` deixa o executável ao lado do arquivo (Capítulos 1 e 2).
- D16. Todo tipo numérico tem `T.min` e `T.max`, e a conversão `T.sat(expr)` (Capítulo 4).
- D17. O tamanho de um array é dado por `.len()`, com parênteses, como em todas as coleções. Substitui o campo `.len` de D6 (Capítulo 4).

### Session 2026-12-09, depois da revisão geral da linguagem

O autor decidiu o que estava pendente, e a revisão geral do livro trouxe regras novas. O que mudou nesta feature:

- D18. O trap `overflow` entra nesta feature: uma conta inteira cujo resultado não cabe no tipo para o programa (Capítulos 3 e 4). Sem ele, a etapa 1 geraria contas que estouram em silêncio, que é o que a linguagem proíbe.
- D19. As formas `wrap(conta)` e `sat(conta)` entram junto, porque são a única saída escrita para o trap de D18 (Capítulo 4). Elas alcançam só os operadores escritos entre os parênteses, e não as funções chamadas ali dentro.
- D20. `str` como tipo continua na etapa 2, com os slices, porque é um slice por dentro. Aqui o texto só existe como literal de formato.
- D21. As comparações não se encadeiam: `a < b == c` pede parênteses (Capítulo 4 e Apêndice E). É a quarta mistura de D9.
- D22. A forma do código segue a gramática do Apêndice E, em `docs/grammar/grizzly.lark`, na parte que esta feature cobre.
- D23. Uma pasta sem `grizzly.toml` é um programa simples, com `main.grz` e os módulos direto nela (Capítulo 14). A pasta `src` pertence aos pacotes, que chegam com o `grizzly.toml`.
- D24. `checked(conta)` fica para a etapa 3, porque devolve um opcional. As rotações `rotl` e `rotr` ficam para a etapa 2.
- D25. O roteiro foi refeito na ordem do livro, em `specs/roteiro.md`. Os números de etapa deste documento seguem o roteiro novo.
- D26. Um literal que não cabe no tipo pedido, como `u8 n = 300;`, e uma conta só com literais e constantes cujo resultado não cabe, como `u8 a = 250 + 10;`, são o erro de compilação `E0214` (Capítulo 4). O trap `overflow` fica para as contas cujo resultado só se conhece ao rodar. Dentro de `wrap(...)` e de `sat(...)` a conta constante é aceita e calculada na compilação. O autor confirmou esta escolha, e também as duas que seguem abaixo.

Pontos que o livro não fixa, e que esta feature decide do modo mais conservador:

- O menor valor de um inteiro com sinal dividido por -1 é trap `div` também dentro de `wrap` e de `sat`, como a divisão por zero.
- O trap `overflow` vale para os tipos inteiros. Em `f32` e `f64` as contas seguem a norma de ponto flutuante.

## Requirements *(mandatory)*

### Functional Requirements

**Linha de comando**

- **FR-001**: `grizzly build <arquivo.grz | diretório>` MUST gerar C, chamar o compilador C e produzir um executável ao lado da entrada. `-o <saída>` escolhe outro lugar.
- **FR-063**: `grizzly run <entrada>` MUST compilar e executar o programa, sem deixar o executável.
- **FR-002**: `grizzly emit-c <entrada>` MUST escrever o C gerado na saída padrão.
- **FR-003**: `grizzly check <entrada>` MUST verificar sem gerar C.
- **FR-004**: O código de saída MUST ser 0 em sucesso e 1 quando há erro de compilação.
- **FR-005**: Quando a entrada é um diretório, o ponto de entrada MUST ser o `main.grz` que está direto nele.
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

- **FR-015**: `T x = expr;` e `auto x = expr;`. `auto` só vale para variáveis locais.
- **FR-016**: Variável local sem inicializador MUST gerar `E0209`.
- **FR-017**: `const T NOME = expr;` no módulo ou local. Atribuir a `const` MUST gerar `E0208`.
- **FR-018**: Nome não declarado MUST gerar `E0101`. Nome duplicado no mesmo escopo MUST gerar `E0102`.
- **FR-019**: `{}` inicializa com zeros. Structs aceitam `{ .campo = valor }`, e um campo não citado recebe zero. Dar campos de struct pela posição MUST gerar `E0002`. Arrays aceitam `{ a, b, c }` com exatamente `N` elementos.

**Expressões**

- **FR-020**: Aritmética `+ - * / %`, comparação `== != < <= > >=`, lógica `&& || !`, bit a bit `& | ^ ~ << >>`.
- **FR-021**: Precedência, da maior para a menor: unários `- ! ~`; `* / %`; `+ -`; bit a bit `<< >> & ^ |`; comparações; `&&`; `||`. Operadores do mesmo nível associam à esquerda.
- **FR-064**: Misturar sem parênteses operadores de bits diferentes entre si, um operador de bits com um aritmético, ou `&&` com `||` MUST gerar `E0004`.
- **FR-066**: Duas comparações seguidas sem parênteses, como `a < b == c`, MUST gerar `E0004`.
- **FR-022**: Atribuições compostas `+= -= *= /= %= &= |= ^= <<= >>=`.
- **FR-023**: Os operandos de um operador binário MUST ter o mesmo tipo depois do alargamento implícito. Caso contrário, `E0201`.
- **FR-024**: Alargamento implícito só quando todo valor da origem cabe no destino.
- **FR-025**: Estreitamento implícito MUST gerar `E0202`.
- **FR-026**: Misturar inteiro com sinal e sem sinal, sem que um caiba no outro, MUST gerar `E0203`.
- **FR-027**: `T(expr)` converte com checagem. Se o valor não couber, trap `convert`.
- **FR-028**: `T.wrap(expr)` converte truncando. `T.sat(expr)` converte parando no limite do tipo.
- **FR-065**: Todo tipo numérico MUST oferecer as constantes `T.min` e `T.max`.
- **FR-029**: Divisão inteira por zero MUST gerar trap `div`, também dentro de `wrap` e de `sat`.
- **FR-067**: Uma soma, subtração, multiplicação ou negação de inteiros cujo resultado não cabe no tipo MUST gerar trap `overflow`. Vale para as atribuições compostas e para tipos com e sem sinal.
- **FR-068**: `wrap(expr)` MUST fazer os operadores aritméticos escritos entre os parênteses darem a volta. `sat(expr)` MUST prendê-los em `T.min` e `T.max`. O efeito não alcança o corpo das funções chamadas ali dentro. O tipo da expressão segue as regras normais.
- **FR-070**: Um literal inteiro que não cabe no tipo pedido, e uma expressão inteira formada só por literais e constantes cujo resultado não cabe no tipo, MUST gerar `E0214` na compilação, a não ser dentro de `wrap(...)` ou de `sat(...)`.
- **FR-069**: Dentro de `wrap(...)`, um deslocamento com contagem maior ou igual à largura do tipo MUST valer zero. Fora dele, é trap `shift`.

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
- **FR-039**: O programa começa em `void main()`. Um programa que chega ao fim termina com código 0.
- **FR-040**: O módulo `std.io` MUST oferecer `io.print(formato, ...)` e `io.println(formato, ...)`. O formato é um literal de texto. Cada `{}` é trocado pelo argumento seguinte, e `{nome}` pelo valor da variável local `nome`. Nesta feature os valores são inteiros, escritos em decimal, e `bool`, escrito como `true` ou `false`. Número de `{}` diferente do número de argumentos MUST gerar `E0205`.

**Structs e arrays**

- **FR-041**: Acesso a campo com `.`, em qualquer profundidade. Campo inexistente MUST gerar `E0207`.
- **FR-042**: Atribuição e passagem de struct ou array MUST copiar o valor inteiro.
- **FR-043**: Índice constante fora dos limites MUST gerar `E0401`.
- **FR-044**: Índice variável fora dos limites MUST gerar trap `bounds`.

**Módulos**

- **FR-045**: Cada arquivo é um módulo. `import a.b;` carrega `a/b.grz`, relativo ao diretório do ponto de entrada. O nome do módulo é o nome do arquivo com sublinhado no lugar do hífen: `import unit_square;` carrega `unit-square.grz`.
- **FR-046**: Só declarações `pub` são visíveis de fora. Acesso a símbolo privado MUST gerar `E0302`. Um campo de struct sem `pub` é privado ao módulo, e o acesso de fora MUST gerar `E0303`.
- **FR-047**: Módulo não encontrado MUST gerar `E0301`.
- **FR-048**: Importações circulares MUST ser aceitas.

**C gerado**

- **FR-049**: C11 válido, sem erros e sem avisos com `cc -std=c11 -Wall -Wextra`.
- **FR-050**: Um arquivo `.c` por módulo, mais um cabeçalho interno.
- **FR-051**: Diretivas `#line` apontam cada instrução para o arquivo e a linha do fonte Grizzly.
- **FR-052**: Nomes legíveis: função `f` do módulo `geom.vec` vira `geom_vec_f`. Variáveis locais mantêm o nome.
- **FR-053**: Nenhum comportamento indefinido alcançável por código Grizzly. O emissor MUST seguir o perfil de emissão de `docs/archive/verificacao.md`:
  - só tipos inteiros de largura fixa, com conversões explícitas em toda operação;
  - aritmética com sinal feita em tipos sem sinal;
  - estouro de soma, subtração, multiplicação e negação checado antes de o resultado ser guardado;
  - divisor zero e o menor valor dividido por -1 checados antes da divisão;
  - contagem de deslocamento checada, e valor deslocado sempre sem sinal;
  - toda subexpressão com efeito em variável temporária própria;
  - reinterpretação de dados só por `memcpy`;
  - faixa checada antes de converter ponto flutuante em inteiro;
  - toda variável inicializada na declaração;
  - sem arrays de tamanho variável, `alloca`, `goto` ou identificadores reservados.
- **FR-061**: Operandos e argumentos MUST ser avaliados da esquerda para a direita.
- **FR-062**: O menor valor de um inteiro com sinal dividido por -1 MUST gerar trap `div`, também dentro de `wrap` e de `sat`.

**Diagnósticos e traps**

- **FR-054**: Formato do livro: a linha `error[E0000]: mensagem`, a linha ` --> arquivo:linha:coluna`, o trecho do fonte com a marca sob o ponto do erro, e as linhas `note:` e `help:` quando houver. As mensagens são em inglês.
- **FR-055**: Erros independentes MUST ser reportados numa só execução.
- **FR-056**: Nenhum programa aceito provoca erro no compilador C.
- **FR-057**: Um trap escreve `trap: <tipo> at arquivo:linha` na saída de erro e termina com código 101. Tipos: `bounds`, `convert`, `div`, `shift`, `overflow`.

**Estrutura para paralelismo**

- **FR-058**: Quatro fases separadas: leitura por arquivo, coleta de assinaturas, checagem de corpos, emissão.
- **FR-059**: A checagem do corpo de uma função recebe só as assinaturas do programa, em estrutura imutável.

### Códigos de erro

| Código | Significado |
| --- | --- |
| E0001 | Caractere ou literal inválido |
| E0002 | Erro de sintaxe |
| E0003 | Corpo sem chaves |
| E0004 | Mistura de operadores que pede parênteses |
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
| E0214 | Valor constante fora da faixa do tipo |
| E0301 | Módulo não encontrado |
| E0302 | Símbolo privado |
| E0303 | Campo privado |
| E0401 | Índice constante fora dos limites |

### Key Entities

- **Módulo**: um arquivo `.grz`, com declarações públicas e privadas.
- **Assinatura**: tipo de uma função, struct ou constante, visível a outros módulos e funções.
- **Diagnóstico**: código, posição no fonte e mensagem.
- **Trap**: falha em execução detectada pelo código gerado.

### Fora de escopo

Slices, `str` como tipo, referências `ref` e `const ref`, dono único, métodos, `rotl` e `rotr` (etapa 2). `enum`, `switch`, `T?`, `T!E`, `checked`, contratos, tipos com faixa, `@test` (etapa 3). Moldes, interfaces e coleções (etapa 4). Pacotes, `grizzly.toml` e as ferramentas `lsp`, `fix`, `vendor` e `--watch` (etapa 5). Closures, pools e `Drop` (etapa 6). Tarefas, canais e travas (etapa 7). `unsafe`, `std.hardware`, `import c` e contas na compilação (etapa 8). Publicação, `bench` e rede (etapa 9). As etapas estão em `specs/roteiro.md`. Nesta feature todo valor é copiado na atribuição e na passagem de parâmetro.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Os 38 casos de `tests/etapa-1/` passam com `cargo test`.
- **SC-006**: Todo caso de `pass/` e de `trap/` roda sem nenhum relato quando o C gerado é compilado com `-fsanitize=address,undefined`.
- **SC-002**: Todo caso de `pass/` compila com `-std=c11 -Wall -Wextra -Werror`.
- **SC-003**: Nenhum caso de `fail/` chega a chamar o compilador C.
- **SC-004**: Um ponto de parada do `gdb` em linha do fonte Grizzly funciona.
- **SC-005**: `cargo clippy -- -D warnings` não reporta nada.
