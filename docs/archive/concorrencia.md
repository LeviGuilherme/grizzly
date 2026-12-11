# Concorrência

Corrida de dados é impossível em código seguro porque nenhuma global mutável existe sem invólucro, e toda mutação exige acesso exclusivo. As regras valem desde a primeira versão; threads e corrotinas são implementadas depois.

## Regras de base

- **Globais.** Uma global é `const`, `Atomic<T>`, `irq_shared T`, `Mutex<T>` ou `thread_local`. Não há outra forma.
- **Marcadores.** `send` (pode ir para outra thread) e `share` (pode ser lido por várias) são deduzidos da estrutura do tipo. Só os tipos primitivos de sincronização os declaram à mão, em `unsafe`.
- **Acesso por bloco.** Travas entregam o dado a um bloco, e a view recebida não pode escapar dele.

## Interrupções

```c
irq_shared Ring rx;

interrupt(USART1) void on_rx() {
    critical (rx) |inout r| { r.push(u8.wrap(UART1.dr.read())); }
}
```

- `critical` desliga interrupções fora de uma ISR e não gera código dentro dela.
- Para filas sem trava, `Spsc<T, N>` se divide em duas pontas lineares, `Tx` e `Rx`. Cada contexto é dono de uma ponta, e o custo é igual ao de uma fila escrita à mão em C.

## Threads

```c
scope |s| {
    s.spawn(|| { worker(in config); });      // pode emprestar variáveis locais
    s.spawn(|| { worker(in config); });
}                                            // espera as duas terminarem

lock (contador) |inout c| { c += 1; }
```

- Threads com escopo emprestam variáveis locais, porque o bloco só termina depois delas.
- Uma thread destacada só recebe valores `send` movidos para dentro dela.

## Corrotinas

- Uma função `async` é compilada para uma máquina de estados, sem pilha própria e sem heap.
- O frame de uma corrotina iniciada é imóvel. Por isso views locais podem atravessar um `await`, sem nada parecido com o `Pin` do Rust.
- O frame fica em variável local, em global ou num pool. O executor é uma biblioteca comum, passada explicitamente.
- Um núcleo de sistema operacional não depende disso: troca de contexto é assembly dentro de `unsafe`.
