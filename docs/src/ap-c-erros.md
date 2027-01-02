# Apêndice C: erros e traps

## Códigos de erro do compilador

Cada mensagem de erro tem um código. Os dois primeiros dígitos dizem a família. `grizzly help` com o código mostra uma explicação longa, com exemplo e conserto.

### E00: escrita

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0001` | Um caractere que não faz parte da linguagem, ou um comentário que não termina | 1 |
| `E0002` | Um símbolo que falta ou que não era esperado | 1 |
| `E0003` | O corpo de um `if`, `while` ou `for` fora de chaves | 2 |
| `E0004` | Uma mistura de operadores que pede parênteses | 4 |
| `E0005` | Código dentro de código além do limite: 256 níveis, ou 10.000 operações em sequência | 4 |

### E01: nomes

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0101` | Um nome que não foi declarado | 4 |
| `E0102` | Um nome que já está em uso | 14 e 20 |
| `E0103` | Um tipo que não existe | 13 |

### E02: tipos e valores

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0201` | Uma forma que a linguagem não aceita naquele lugar | 4 |
| `E0202` | Uma conversão que precisa ser escrita, também de bytes para texto | 4 e 6 |
| `E0203` | Tipos com e sem sinal na mesma conta | 4 |
| `E0204` | Uma condição que não é `bool` | 4 |
| `E0205` | Um valor de um tipo onde se espera outro | 4 |
| `E0206` | Uma função que não devolve valor em todos os caminhos, ou uma que nunca deveria retornar e retorna | 4 |
| `E0207` | Um campo que não existe | 8 |
| `E0208` | Uma atribuição a uma constante, ou ao que uma closure copiou para si | 4 e 22 |
| `E0209` | Uma variável sem valor inicial | 4 |
| `E0210` | Um resultado que não foi usado | 7 |
| `E0211` | Um texto que não cabe na capacidade do tipo | 16 |
| `E0212` | Um `{}` para um tipo sem valor zero, ou que guarda um valor assim | 8 e 22 |
| `E0213` | Um caso de `select` sem o `else` do canal fechado | 25 |
| `E0214` | Um valor que não cumpre um contrato ou uma faixa | 12 |
| `E0215` | Uma closure que carrega mais do que o seu `Closure<F, N>` guarda | 22 |
| `E0216` | `auto` no lugar de um tamanho, num item público ou num campo | 22 |
| `E0217` | Um atributo fora do lugar, dois campos com o mesmo nome em `@named`, um teste com parâmetros ou resultado que um teste não tem, ou um `@export` sem nome ou numa função que não é `pub` | 20 |

### E03: módulos e visibilidade

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0301` | Um módulo que não foi encontrado | 14 |
| `E0302` | Um item privado de outro módulo, ou um tipo privado no que é público | 13 |
| `E0303` | Um campo privado de outro módulo | 14 |
| `E0304` | Uma struct de campos privados criada fora do módulo, sem `Zero` | 14 |
| `E0305` | Um módulo, ou uma parte dele, que não existe para o alvo, ou que precisa de tarefas numa biblioteca para o C, ou do que o pacote de um chip não tem | 30 e 31 |
| `E0306` | Um campo ou um valor do `grizzly.toml` ou do `grizzly.lock` que não vale | 14, 30 e 34 |
| `E0307` | Uma dependência que não pode ser usada: a pasta não existe, não é uma biblioteca, tem outro nome, os pacotes dependem um do outro, ou não há como baixá-la | 14 |
| `E0308` | Pedidos de versão que nenhuma tag atende | 14 |
| `E0309` | Arquivos de uma dependência que não batem com o `grizzly.lock` | 14 |
| `E0310` | Um pacote que pede outra versão do Grizzly | 14 e 34 |

### E04: posições conhecidas na compilação

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0401` | Uma posição constante fora do array | 4 |
| `E0402` | Um texto constante cortado no meio de uma letra | 6 |

### E05: donos, referências e tarefas

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0501` | Um valor alterado enquanto uma referência a ele está em uso, ou por duas tarefas | 5 e 25 |
| `E0502` | Um argumento que será alterado e não foi passado com `&` | 5 |
| `E0503` | Um valor usado depois de movido | 6 |
| `E0504` | Uma referência que viveria mais do que o valor | 6 |
| `E0505` | Uma alteração por uma referência só de leitura | 6 |
| `E0506` | Um resultado que não vem de onde a assinatura diz | 18 |
| `E0507` | Uma struct pública com referências sem `ref struct` | 14 |
| `E0508` | Uma referência guardada sem que a assinatura diga | 18 |
| `E0509` | Um campo que aponta para outro campo da mesma struct | 8 |
| `E0510` | Um valor de um tipo `Linear` que não foi consumido | 24 |
| `E0511` | Travas pegas em ordens opostas, ou a mesma trava pega duas vezes | 26 |
| `E0512` | Uma pilha que não pode ser calculada nem crescer, ou que passa do tamanho declarado | 26 |
| `E0513` | Um `spawn` num grupo supervisionado | 26 |

### E06: enums, opcionais e erros

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0601` | Um `switch` que não trata todos os casos | 9 |
| `E0602` | Um opcional usado sem conferir | 10 |
| `E0603` | Um `case` que nunca é alcançado | 10 |
| `E0604` | Um erro que não foi tratado | 11 |
| `E0605` | Um `try` numa função que não pode devolver aquele erro | 12 |

### E07: moldes e interfaces

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0701` | Uma operação que nem todo tipo do molde aceita | 17 |
| `E0702` | Um tipo que não serve ao molde | 18 |
| `E0703` | Um valor que não atende ao `where` | 18 |
| `E0704` | Uma interface declarada e não cumprida | 18 |
| `E0705` | Duas interfaces que pedem uma função com o mesmo nome, ou a mesma interface declarada duas vezes | 18 e 22 |
| `E0706` | Um `extend` fora do módulo da interface e do módulo do tipo | 18 |
| `E0707` | Um molde que pede versões de si mesmo em mais de 64 níveis | 18 |

### E08: `unsafe` e hardware

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0801` | Uma operação insegura sem a marca `unsafe`, uma marca sem nada a marcar, ou um pacote que não declara as que tem | 29 |
| `E0802` | Campos de registrador ou de bits que se sobrepõem, ou fora do alinhamento, e uma referência para um deles que não pode existir | 29 |
| `E0803` | Uma espera dentro de um tratador de interrupção, de um `Critical`, da `on_trap` ou de uma função que o C chama | 30 |
| `E0804` | Um campo de bits cujo tipo não cabe na largura | 30 |
| `E0805` | O que não atravessa a fronteira com o C: um cabeçalho com erro, algo dele que não tem forma em Grizzly, uma função exportada com um tipo que o C não tem, ou uma função que não é exportada no lugar de uma que o C vai chamar | 30 |

### E09: na compilação

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `E0901` | Uma função que não pode rodar na compilação | 32 |
| `E0902` | Uma constante cuja conta termina em trap, ou passa do limite de passos | 32 |
| `E0903` | Um `assert` de módulo que é falso | 32 |
| `E0904` | Uma opção de pacote que não existe | 32 |
| `E0905` | Algo que o pacote proibiu a si mesmo com `forbid`, ou um trap possível numa função `@no_traps` | 30 |

## Avisos do compilador

Um código que começa com `W` é um aviso: ele aponta algo que vale corrigir, mas não impede a compilação. Com `--deny-warnings`, um aviso faz o comando terminar com erro, o que serve à integração contínua.

| Código | O que aponta | Capítulo |
| --- | --- | --- |
| `W0001` | Um item público sem documentação, com `grizzly check --docs` | 33 |

## Traps

Um trap interrompe o programa no ponto em que um defeito foi detectado. Num computador, ele escreve o tipo, o arquivo e a linha, e encerra o programa com o código de saída 101. Num microcontrolador, ele para o chip (Capítulos 29 e 30).

| Trap | Quando acontece | Capítulo |
| --- | --- | --- |
| `overflow` | Uma conta cujo resultado não cabe no tipo | 4 |
| `bounds` | Uma posição fora de um array ou slice | 4 |
| `utf8` | Um texto cortado no meio de uma letra | 6 |
| `convert` | Uma conversão cujo valor não cabe no tipo de destino | 4 |
| `div` | Uma divisão inteira por zero | 4 |
| `shift` | Um deslocamento de bits maior ou igual ao tamanho do tipo | 4 |
| `handle` | O handle de um valor que já saiu do pool | 24 |
| `empty` | Um lugar de onde o valor foi retirado | 24 |
| `stack` | Uma tarefa que passou do limite da pilha dela, ou para a qual não havia memória | 26 |
| `deadlock` | Tarefas que esperam umas pelas outras | 26 |
| `poisoned` | Uma trava marcada pela falha de outra tarefa | 26 |
| `contract` | Uma chamada que não cumpre o contrato da função, um segundo tratador para a mesma interrupção, ou um ponteiro nulo onde não pode haver um | 12 |
| `panic` | Um pedido do próprio programa | 12 |
| `assert` | Um `assert` falso. A mensagem começa com `assert failed`, e não com `trap` | 12 |
| `io` | Uma escrita num arquivo que falhou | 6 |
| `input` | A entrada que acabou antes da resposta de um `io.ask` | 3 |
