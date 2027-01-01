# Apêndice D: atributos

Um atributo é escrito antes de uma declaração, com `@`, e muda como o compilador a trata. A lista é fechada: um programa não cria atributos. O atributo de uma função, de uma struct ou de um enum ocupa a sua própria linha, antes da declaração. O de um campo fica na mesma linha que ele. `grizzly fmt` arruma os dois casos.

| Atributo | Onde | O que faz | Capítulo |
| --- | --- | --- | --- |
| `@at(offset)` | Num campo | Fixa a posição do campo dentro da struct | 29 |
| `@packed` | Numa struct | Tira os espaços entre os campos | 30 |
| `@align(n)` | Numa struct ou num campo | Exige um alinhamento maior | 30 |
| `@as(T)` | Numa struct | Guarda a struct inteira num inteiro `T` | 30 |
| `@bits(start, width)` | Num campo de uma struct `@as` | Põe o campo numa faixa de bits | 30 |
| `@named("texto")` | Num campo | O nome que `field.label` dá a quem percorre a struct | 32 |
| `@skip` | Num campo | Diz a quem percorre a struct, com `field.skip`, que o campo fica de fora | 32 |
| `@no_traps` | Numa função, ou numa função de interface | Só compila se nenhum trap for possível nela nem no que ela chama | 30 |
| `@export("nome")` | Numa função | Oferece a função ao C, com aquele nome, e deixa usá-la onde o C pede um ponteiro para função | 30 |
| `@pure` | Num campo que guarda uma `fn` ou numa função de interface | Promete que a função não altera pools, não pega travas e não espera | 24 e 26 |
| `@changes(A, B)` | Num campo que guarda uma `fn` ou numa função de interface | Promete que a função só altera os pools da lista | 24 |
| `@deprecated("texto")` | Num item público | Avisa a quem usa que o item vai sair | 33 |
| `@test` | Numa função sem parâmetros, ou só com `const u8[]` | A função é um teste, e não entra no programa; com os bytes, ela recebe as entradas guardadas e as de `--fuzz` | 19 e 20 |
| `@bench` | Numa função | A função é uma medição de tempo | 20 |
| `@trap(tipo)` | Num teste que não recebe bytes | O teste passa se parar com aquele trap | 20 |
