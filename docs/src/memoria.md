# Segurança de memória

A segurança vem de quatro mecanismos verificados na compilação: dono único, empréstimos, views e inicialização definida. Nenhum deles exige anotação de lifetime no caso comum.

## Dono único e move

- Todo valor tem um dono. Atribuir ou passar por valor move, e usar um valor movido é erro de compilação.
- Tipos formados só por dados simples são marcados `copy` e copiam em vez de mover.
- No fim do escopo o compilador chama a função `drop` do tipo, se houver.
- Uma `linear struct` não pode ser descartada em silêncio: precisa ser consumida por uma função. Serve para handles e recursos que exigem liberação explícita.

```c
void demo(Arena arena) {
    Buffer b = buffer_new(arena);
    append(&b, 42);
    Buffer c = b;                     // move: c passa a ser o dono
    append(&b, 1);                    // erro de compilação: b foi movido
}
```

## Empréstimos

- `in T` dá leitura compartilhada e `inout T` dá acesso exclusivo.
- A regra é a do Rust: vários leitores ou um único escritor, nunca os dois.
- Como `inout` garante exclusividade, o C gerado usa `restrict` nesses ponteiros.

## Views

Uma view é um valor que aponta para dados de outro dono. São views: slices, `in T` e `inout T` em variáveis locais e retornos, toda `view struct`, e todo tipo genérico instanciado com uma view (`List<str>`).

1. **Vida.** Uma view não vive mais que a sua origem.
2. **Bloqueio.** Enquanto a view é usada, a origem fica congelada (view de leitura) ou travada (view exclusiva). O bloqueio termina no último uso da view.
3. **Retorno.** O retorno de uma função é tratado como emprestado de todos os parâmetros por referência. A anotação opcional `from(a)` restringe a origem a um parâmetro e aceita caminhos de campo quando as origens diferem.
4. **Armazenamento.** Views não entram em pools nem em threads destacadas. Em struct comum ou global, um campo de tipo view só aceita dados estáticos, como literais.

```c
view struct Args { str[8] items; u8 count; }

Args split(in str line);                 // o resultado empresta de line

inout u32 slot(inout Table t, in str key) from(t);   // empresta só de t

void demo(inout Table t) {
    inout u32 s = &t.slot("rpm");
    s += 1;                              // t fica travada até aqui
    t.clear();                           // permitido: s não é mais usada
}
```

### Views com várias origens

Uma `view struct` cumpre o papel das structs com parâmetro de lifetime do Rust, sem nenhum parâmetro no tipo. Dentro de uma função, o compilador acompanha a origem de cada campo separadamente. Entre funções, a assinatura declara as origens com `from`, usando caminhos de campo.

```c
view struct Entry { str key; str val; }

Entry entry(in str k, in str v) from(.key: k, .val: v);

str key_of(in Entry e) from(e.key);

void demo(in str k) {
    u8[16] buf = {};
    Entry e = entry(k, buf[0..4]);       // e.key vem de k, e.val vem de buf
    str key = e.key_of();                // key vem só de k
    buf[0] = 1;                          // permitido: e.val não é mais usado
    print(key);                          // key continua válida
}
```

Sem `from`, vale a regra conservadora: todo campo do resultado empresta de todos os parâmetros por referência.

## Demais garantias

- **Inicialização definida.** Ler uma variável antes de atribuí-la é erro.
- **Limites.** Todo índice é checado. A checagem some quando o compilador prova a faixa, por condição anterior (`i < s.len`), por máscara (`i & 63`) ou por `for (x in s)`.
- **Sem nulo.** Ausência só existe em `T?`, e o acesso exige teste.
