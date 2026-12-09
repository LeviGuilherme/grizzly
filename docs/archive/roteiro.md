# Roteiro de implementação

São nove etapas, e cada uma termina com uma linguagem usável e com um programa real portado para ela.

1. **Núcleo.** Analisador, tipos primitivos, structs, funções, módulos, emissão de C com `#line`. Perfil de emissão e sanitizadores na suíte de testes.
2. **Segurança básica.** Slices, `T?`, `enum` com dados, `switch` exaustivo, inicialização definida, overflow com trap. `grizzly test`, `grizzly fmt` e o gerador automático de programas.
3. **Donos.** Grizzly Core escrito antes do verificador. Moves, `drop`, `linear struct`, parâmetros `in` e `inout`.
4. **Views.** Views locais e de retorno, `view struct`, `from()`, eliminação de checagens por faixa. Primeira medição de custo zero.
5. **Embarcados.** `unsafe` com suas regras e o modo verificado, `mmio`, layout, `interrupt`, `critical`, `Atomic`, importação de headers C. Marco: primeiro firmware real.
6. **Estruturas e abstração.** Pools, alocadores, generics, interfaces, `T!E`. Dependências e pacotes.
7. **Metaprogramação.** `comptime` e closures.
8. **Threads.** `send` e `share`, `scope`, `Mutex`, `Spsc`.
9. **Corrotinas.** Funções `async`, frames imóveis, executor de exemplo.

Teste de estresse final: um núcleo mínimo com agendador, alocador e driver de UART, com `unsafe` restrito a poucos pontos pequenos e revisáveis.

A etapa 1 está detalhada em `specs/001-nucleo/`, no formato do Spec Kit, com a suíte de aceitação em `tests/etapa-1/`.
