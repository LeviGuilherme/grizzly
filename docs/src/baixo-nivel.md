# Baixo nível e embarcados

Dentro de `unsafe`, Grizzly tem tudo o que o C tem, com o mesmo custo. Fora dele, o acesso ao hardware passa por tipos que tornam cada leitura e escrita explícita.

- **`unsafe { ... }`.** Libera ponteiros crus `T*` com aritmética, conversões entre ponteiros, `asm`, chamadas a funções C e índice sem checagem (`s.unchecked(i)`).
- **Layout.** Structs seguem o layout do C por padrão, para compatibilidade binária. `packed` e `align(n)` ajustam, e `bits struct` define campos de bits com ordem fixa, igual em todo compilador.
- **Registradores.** `mmio<u32>` só oferece `read()` e `write()`. Um bloco `unsafe device` associa um grupo de registradores a um endereço.
- **Interrupções.** `interrupt(VETOR)` declara o tratador e o coloca na tabela de vetores.
- **Posicionamento.** `const` vai para a flash e `section(".ramfunc")` escolhe a seção.
- **Interop com C.** `import c "stm32f1xx.h";` torna as declarações do header chamáveis em `unsafe`. `export` gera um header para o C chamar Grizzly.
- **Biblioteca em duas camadas.** `core` não aloca e funciona sem sistema operacional. `std` acrescenta coleções e E/S, sempre com alocador explícito.

```c
unsafe device UART1 at 0x4001_3800 {
    mmio<u32> sr;
    mmio<u32> dr;
}

bits struct Status : u32 {
    bool rx_ready : 1;
    bool tx_empty : 1;
    u32  _        : 30;
}
```

As condições que o código `unsafe` deve garantir estão em [Verificação](verificacao.md#regras-de-unsafe-e-modo-verificado).

## Vetorização

Núcleos numéricos, como multiplicação de matrizes em inferência de IA, precisam de instruções SIMD.

- `vec<f32, 8>` é um tipo vetorial portátil, com operadores aritméticos elemento a elemento. O C gerado usa as extensões vetoriais do compilador.
- As instruções específicas de cada processador ficam disponíveis em `unsafe`, pela importação dos headers C correspondentes.
- `align(n)` em arrays e structs garante o alinhamento que essas instruções exigem.
