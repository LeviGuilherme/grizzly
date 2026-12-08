# Compilador e depuração

O compilador traduz Grizzly para C11 legível, e toda mensagem de erro e toda sessão de depuração apontam para o fonte Grizzly, não para o C gerado.

Etapas: análise sintática, checagem de tipos, verificação de moves e views, monomorfização, emissão de C.

A primeira versão do compilador é escrita em Rust. Depois da etapa 6 do roteiro, ele é reescrito em Grizzly, como teste de estresse da linguagem.

- **Diretivas `#line`.** O depurador e os avisos do compilador C mostram arquivo e linha do fonte Grizzly.
- **Nomes legíveis.** Funções saem como `modulo_funcao` e variáveis locais mantêm o nome, para o C gerado servir de ferramenta de inspeção.
- **Erros só do Grizzly.** Todo erro de tipo é detectado antes da emissão. Uma reclamação do compilador C é defeito do compilador Grizzly.
- **Traps localizados.** Cada trap informa arquivo e linha, ou um código numérico compacto quando a flash é pequena.
- **Impressão no depurador.** Scripts para o GDB mostram slices, opcionais e enums como no fonte.
- **Informação de aliasing.** Parâmetros `inout` viram ponteiros `restrict`, o que permite otimizações que C escrito à mão raramente recebe.
- **Compilação separada.** Cada módulo vira uma unidade C, sem headers para reprocessar.

## Compilação paralela e incremental

Toda verificação é local a uma função, e é isso que permite compilar em paralelo. A assinatura carrega tudo de que os chamadores precisam: tipos, `in`, `inout` e `from`.

1. **Leitura.** Cada arquivo é analisado numa tarefa própria. Sem headers nem pré-processador, nenhum arquivo depende de outro nessa fase.
2. **Assinaturas.** O compilador coleta tipos e assinaturas de todos os módulos. É a única fase global, e é curta.
3. **Corpos.** Cada função é checada (tipos, moves, views) em paralelo, consultando só assinaturas.
4. **Emissão.** Cada módulo vira um arquivo C, e os compiladores C rodam em processos paralelos. É onde está a maior parte do tempo.

Regras da linguagem que sustentam isso:

- Assinaturas de função têm tipos completos. `auto` só vale em variáveis locais.
- Origens de views nunca são deduzidas do corpo de outra função.
- Cada instância de um genérico é gerada uma vez, numa tabela compartilhada entre módulos.
- `comptime` é avaliado sob demanda: a função chamada na compilação é checada antes, na ordem que a dependência exigir.

Recompilação incremental: o compilador guarda um resumo da interface pública de cada módulo. Uma mudança só em corpos de função não recompila os módulos dependentes.
