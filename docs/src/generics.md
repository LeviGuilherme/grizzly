# Generics, interfaces, erros e comptime

Estes recursos cobrem o que o Rust faz com traits, `Result` e macros, com menos mecanismos.

## Generics e interfaces

- **Generics.** `struct List<T>` e `T max<T: Ord>(T a, T b)`. São monomorfizados, então não custam nada em execução.
- **Checagem na definição.** O corpo de uma função genérica só usa o que as interfaces declaradas permitem. O erro aparece uma vez, na definição, e não em cada uso.
- **Interfaces estruturais.** Um tipo satisfaz uma interface se as funções exigidas existirem. Declarar `struct Task : Ord` é opcional e antecipa o erro para a declaração do tipo.
- **Tipos e constantes associados.** `interface Iterator { type Item; Item? next(inout Self it); }`. O tipo associado é deduzido da assinatura de `next`.
- **Valores como parâmetro.** `struct Ring<T, usize N>` aceita qualquer valor conhecido na compilação.
- **Métodos de extensão.** Uma função genérica sobre uma interface vale para todo tipo que a satisfaz: `usize count<I: Iterator>(inout I it)` é chamada como `it.count()`.
- **Especialização.** `comptime if (T is copy) { ... }` escolhe a implementação conforme o tipo.
- **Operadores.** `a + b` chama `add(a, b)` quando o tipo satisfaz `Add`. Serve para vetores e ponto fixo.
- **Iteradores que emprestam.** `in T next(inout Self it)` retorna uma view do próprio iterador. Como não há lifetimes, isso dispensa os mecanismos avançados que o Rust exige para o mesmo caso.
- **Despacho dinâmico opcional.** `dyn Writer` é um par de ponteiros (dado e tabela de funções). Serve para conter o tamanho do binário, que cresce com a monomorfização.

## Erros

- **Erros como valores.** `u8!IoError read()` retorna valor ou erro. `try read()` propaga o erro e `read() else { ... }` trata no local. Não há exceções nem desempilhamento.
- **Falhas irrecuperáveis.** Índice fora dos limites, overflow e `panic` chamam um tratador de trap definido pelo programa.

## Comptime e closures

- **`comptime`.** Funções comuns avaliadas na compilação geram tabelas e constantes. A reflexão de tipos em `comptime` substitui macros procedurais, por exemplo para gerar serialização.
- **Closures.** `|x| x + 1` captura por empréstimo (e então é uma view) ou por move. Nenhuma closure aloca.

```c
const u32[256] CRC_TABLE = comptime crc32_table(0xEDB88320);

u32!ParseError parse_u32(in str s) {
    if (s.len == 0) { return ParseError.Empty; }
    u32 n = 0;
    for (ch in s) {
        if (ch < '0' || ch > '9') { return ParseError.NotDigit; }
        n = try checked_mul(n, 10);
        n = try checked_add(n, ch - '0');
    }
    return n;
}
```

## Qual implementação vale

Quando mais de um módulo define a mesma função de interface para o mesmo tipo, a escolha é sempre visível no código e nunca muda em silêncio.

1. **Implementação canônica.** A função definida no módulo do tipo, ou no módulo da interface, vale em todo o programa, sem anotação.
2. **Extensão.** Qualquer outro módulo pode definir a função para um tipo alheio. Ela nunca é escolhida automaticamente.
3. **Escolha explícita.** Para usar uma extensão, o código a nomeia no uso: `sort<Task with sched.less>(&fila)`. Um `import` nunca muda qual implementação é chamada.
4. **A escolha faz parte do tipo.** `Map<Task>` e `Map<Task with outro.hash>` são tipos diferentes. Um mapa criado com uma função nunca é lido com outra.

Sem `with`, só a implementação canônica é considerada, e a falta dela é erro de compilação. Um nome de tipo guarda a escolha para não repeti-la: `type FilaPorHora = List<Task with sched.less>;`. Como cada instância de genérico já é identificada pelo genérico e por seus argumentos, basta incluir as funções escolhidas nessa identificação.

```c
// módulo sched: extensão para um tipo de outro módulo
import tasks;

bool less(in tasks.Task a, in tasks.Task b) { return a.wake_at < b.wake_at; }

void reorder(inout List<tasks.Task> fila) {
    sort<tasks.Task with less>(&fila);    // a escolha aparece no uso
}
```
