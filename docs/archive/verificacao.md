# Verificação da linguagem e do compilador

Seis mecanismos sustentam a promessa de segurança e de custo zero. Cada um entra no roteiro na etapa em que passa a ter o que verificar.

## Núcleo formal

As regras de donos, empréstimos e views são escritas como um cálculo mínimo, chamado Grizzly Core, antes de o verificador ser implementado. O documento tem a sintaxe do núcleo, as regras de tipo e o enunciado da propriedade de segurança: um programa aceito nunca acessa memória liberada, fora dos limites ou em corrida. Uma prova mecanizada é um passo posterior e opcional.

## Geração automática de programas

Um gerador produz programas Grizzly aleatórios e os submete ao compilador.

- Todo programa aceito é compilado com os sanitizadores de endereço e de comportamento indefinido do compilador C e executado. Qualquer relato do sanitizador é um furo de segurança do Grizzly.
- Um segundo gerador produz programas com uma violação conhecida (uso depois de mover, view que escapa). Qualquer um que seja aceito é um furo do verificador.

## Regras de unsafe e modo verificado {#regras-de-unsafe}

Código `unsafe` deve garantir seis condições, porque o código seguro e o otimizador contam com elas:

1. Um ponteiro cru só é lido ou escrito enquanto o objeto apontado existe.
2. Enquanto existe um `inout` para um dado, nenhum ponteiro cru para ele é usado.
3. Enquanto existe um `in` para um dado, nenhum ponteiro cru escreve nele.
4. Todo valor entregue ao código seguro é válido para o seu tipo: `bool` é 0 ou 1, um `enum` está entre as variantes, um handle aponta para um slot vivo.
5. Toda memória lida foi inicializada.
6. Dados vistos por mais de uma thread ou interrupção só são tocados por meio dos tipos de sincronização.

`grizzly test --checked` confere essas condições em execução: ponteiros crus carregam origem e limites, e cada empréstimo é registrado numa tabela. Uma violação gera trap com arquivo e linha. O modo é lento e serve só para testes.

## Perfil de emissão

O emissor usa uma lista fechada de construções C, todas com comportamento definido:

- **Inteiros.** Só tipos de largura fixa. Toda operação tem conversões explícitas, sem depender da promoção de inteiros do C. Aritmética com sinal é feita em tipos sem sinal ou com as funções de overflow checado.
- **Divisão.** Divisor zero e o caso mínimo dividido por -1 são checados antes.
- **Deslocamentos.** A contagem é checada, e o valor deslocado é sempre sem sinal.
- **Ordem de avaliação.** Operandos e argumentos são avaliados da esquerda para a direita. Toda subexpressão com efeito vai para uma variável temporária própria.
- **Reinterpretação de dados.** Sempre por `memcpy`, nunca por conversão entre ponteiros de tipos diferentes.
- **Ponto flutuante para inteiro.** A faixa é checada antes da conversão.
- **Memória.** Toda variável é inicializada na declaração. Nenhum ponteiro é calculado para fora do objeto.
- **Fora do perfil.** Arrays de tamanho variável, `alloca`, `goto` e identificadores reservados não são emitidos.

A suíte de testes compila todo programa com `-Wall -Wextra -Werror` e com os sanitizadores, e exige zero relatos.

## Medição de custo zero

Um conjunto de programas é escrito em três versões: Grizzly com abstrações (iteradores, closures, genéricos), Grizzly com laços simples, e C. As três devem ter desempenho equivalente, e a diferença tolerada é fixada junto com o conjunto. Uma abstração que não passa na medição não entra na biblioteca padrão.

## Ferramentas no comando grizzly

| Comando | Função | Etapa |
| --- | --- | --- |
| `grizzly build`, `check`, `emit-c` | Compilar, verificar, mostrar o C gerado | 1 |
| `grizzly test` | Rodar funções marcadas como teste | 2 |
| `grizzly fmt` | Formatar o código num estilo único | 2 |
| `grizzly bench` | Medição de custo zero | 4 |
| `grizzly test --checked` | Modo verificado para `unsafe` | 5 |
| `grizzly add`, arquivo de projeto | Dependências e pacotes | 6 |
