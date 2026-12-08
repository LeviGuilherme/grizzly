# Introdução

Grizzly é uma linguagem de sistemas e embarcados com a sintaxe do C e a segurança de memória e de concorrência do Rust, verificadas na compilação. A meta de projeto é não perder para nenhuma das duas em nada que dependa da linguagem.

O nome vem do urso-pardo das Montanhas Rochosas, que é o símbolo da linguagem. Os arquivos-fonte usam a extensão `.grz`. O compilador se chama `grizzly`, e `grz` é um alias com o mesmo comportamento.

O alvo são programas limitados por CPU, com pouca memória: firmware, drivers, núcleos de sistema operacional, bases de dados, núcleos numéricos e bibliotecas de baixo nível.

## Princípios

Seis princípios decidem os casos duvidosos:

1. **Paridade com C.** Tudo o que C faz, Grizzly faz com o mesmo custo. No pior caso, dentro de um bloco `unsafe`.
2. **Paridade com Rust.** Código seguro não tem use-after-free, double-free, acesso fora dos limites, ponteiro nulo nem corrida de dados.
3. **Custo zero.** As garantias são provadas na compilação. Uma checagem em execução só existe onde a prova falha, e sempre pode ser vista e evitada.
4. **Sem runtime.** Não há coletor de lixo, o heap é opcional e todo alocador é passado explicitamente.
5. **Simplicidade.** A linguagem e o compilador cabem na cabeça de uma pessoa. O caso comum não exige anotações de lifetime.
6. **Saída em C.** O compilador gera C11, o que dá otimização, portabilidade e acesso a todas as bibliotecas C.

## Estado do projeto

A linguagem está especificada, e o compilador ainda não existe. Este livro descreve o desenho completo. O [roteiro](roteiro.md) diz em que etapa cada parte é implementada, e a página [Decisões a confirmar](decisoes.md) lista os pontos ainda não fechados.

## Como ler

Os capítulos de "A linguagem" podem ser lidos em ordem. Quem conhece C pode começar pela [Sintaxe](sintaxe.md) e seguir para [Segurança de memória](memoria.md), que é o capítulo central. O [Exemplo completo](exemplo.md) mostra todas as partes juntas num firmware pequeno.
