# Comparação com C e Rust

No desenho, Grizzly empata ou ganha em tudo o que depende da linguagem. Perde em maturidade, ecossistema e solidez comprovada, que nenhuma decisão de projeto resolve: só tempo de uso.

## Qualidades do C que o Grizzly mantém

- **Sintaxe familiar.** Tipo antes do nome, chaves e ponto e vírgula. Quem lê C lê Grizzly.
- **Controle total.** O programador decide o layout dos dados, onde cada coisa é alocada e quando é liberada.
- **Sem runtime.** Não há coletor de lixo nem código escondido rodando junto com o programa.
- **Custo previsível.** O que está escrito é o que executa. Nenhuma operação aloca ou copia sem aparecer no código.
- **Portabilidade.** Roda em qualquer plataforma que tenha um compilador C.
- **Bibliotecas C.** Headers C são importados diretamente, sem camada de ligação.
- **Linguagem pequena.** Poucos conceitos, e um compilador que uma pessoa consegue entender por inteiro.

## Qualidades do Rust que o Grizzly mantém

- **Segurança de memória na compilação.** Sem use-after-free, double-free ou acesso fora dos limites em código seguro.
- **Sem corridas de dados.** O compilador recusa o acesso simultâneo a dados mutáveis.
- **Dono único e move.** Cada recurso tem um responsável, e a liberação é automática.
- **Sem nulo.** A ausência de valor aparece no tipo (`T?`) e precisa ser tratada.
- **Erros como valores.** `T!E` não pode ser ignorado por descuido.
- **Tipos soma e `switch` exaustivo.** O compilador avisa quando um caso foi esquecido.
- **Generics sem custo.** Código genérico compila para o mesmo que código escrito à mão.
- **`unsafe` delimitado.** O código que foge das regras fica em blocos marcados e fáceis de revisar.
- **Ferramentas num só comando.** Compilar, testar e formatar pelo mesmo programa.

## Gargalos do C que o Grizzly resolve

| Gargalo do C | Como o Grizzly resolve |
| --- | --- |
| Erros de memória: uso depois de liberar, liberação dupla, estouro de buffer | Donos, views e índices checados |
| Arrays que viram ponteiros e perdem o tamanho | Slices carregam ponteiro e tamanho |
| Ponteiro nulo | `T?`, com teste obrigatório |
| Comportamento indefinido: overflow, ordem de avaliação, variável não inicializada | Tudo tem comportamento definido; falhas viram trap |
| Corridas de dados entre threads e interrupções | Globais só com invólucro; mutação exige acesso exclusivo |
| Headers, protótipos e pré-processador | Módulos, ordem livre de declarações e `comptime` |
| Conversões implícitas que perdem dados | Só alargamento é implícito |
| Uniões sem etiqueta e `switch` com queda | `enum` com dados e `switch` exaustivo |
| Código de erro que pode ser ignorado | `T!E` com `try` e `else` |
| Código genérico por macros ou `void*` | Generics com checagem de tipos |
| Declarações difíceis de ler | Tipos lidos da esquerda para a direita |

## Gargalos do Rust que o Grizzly resolve

| Gargalo do Rust | Como o Grizzly resolve |
| --- | --- |
| Anotações de lifetime espalhadas pelo código | Views com origem deduzida; `from()` só quando as origens diferem |
| Estruturas com ciclos são difíceis de escrever | Pools com três níveis de handle |
| Compilação lenta | Verificação local por função, em paralelo; sem macros procedurais |
| `Pin` e a complexidade do `async` | Frames de corrotina imóveis |
| Não se pode implementar uma interface alheia para um tipo alheio | Extensões, escolhidas com `with` no uso |
| Alvos limitados aos que o LLVM suporta | Saída em C11 |
| Usar bibliotecas C exige gerar ligações | Importação direta de headers |
| Alocação implícita na biblioteca padrão | Alocador sempre passado como argumento |
| Macros procedurais, um segundo modo de programar | `comptime`, com a mesma linguagem |
| Sintaxe e conceitos novos para quem vem do C | Sintaxe do C e menos conceitos |

Essas soluções estão no desenho. As tabelas abaixo dizem em que ponto cada uma ainda precisa ser comprovada.

## Contra C

| Critério | Situação | Como |
| --- | --- | --- |
| Velocidade | Igual ou melhor | Checagens eliminadas por prova, `restrict` automático, `unchecked` em `unsafe` |
| Uso de memória | Igual | Sem runtime; um slice ocupa o mesmo que ponteiro mais tamanho |
| Controle de baixo nível | Igual | `unsafe`, layout do C, `asm` |
| Portabilidade | Igual | Saída em C11 |
| Bibliotecas | Igual | Importação direta de headers C |
| Segurança | Melhor | Verificada na compilação |
| Sintaxe | Melhor | Sem declaradores em espiral, headers ou pré-processador |
| Tempo de compilação | Um pouco pior | Há uma etapa antes do compilador C |
| Ferramentas e maturidade | Pior | C tem décadas de ferramentas |

## Contra Rust

| Critério | Situação | Como |
| --- | --- | --- |
| Segurança de memória | Igual, a comprovar | Donos, empréstimos e views |
| Corridas de dados | Igual, a comprovar | Globais com invólucro, `send` e `share` |
| Referências guardadas e retornadas | Igual, a comprovar | Views e `from()` com caminhos de campo |
| Grafos e ciclos | Melhor | Pools com três níveis de handle |
| Anotações de lifetime | Melhor | Nenhuma no caso comum |
| Async em embarcados | Igual, planejado | Corrotinas sem heap, sem `Pin` |
| Alvos embarcados | Melhor | Qualquer plataforma com compilador C |
| Tempo de compilação | Melhor, como meta | Verificação local por função, em paralelo; sem macros procedurais |
| Generics | Igual, a comprovar | Tipos associados, valores como parâmetro, especialização em comptime |
| Ecossistema | Pior | Compensado em parte pelas bibliotecas C |
| Solidez comprovada | Pior | As regras do Rust têm anos de uso e estudo formal |

## Em aberto

- **Solidez das views.** As regras, incluindo as origens por campo, precisam de uma suíte de programas que devem ser rejeitados, escrita antes do verificador.
- **Funções `async` coloridas.** Uma função `async` só é chamada por outra `async` ou por um executor. Falta avaliar se vale a pena um mecanismo para escrever bibliotecas que sirvam aos dois modos.
- **Entrega da ponta `Tx` à interrupção.** Falta definir a forma exata de tornar uma ISR dona de um valor linear.
- **Esforço.** A especificação completa é trabalho de anos para uma pessoa. O roteiro entrega um subconjunto usável a cada etapa.
