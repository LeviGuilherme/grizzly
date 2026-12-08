# Suíte de aceitação

Cada caso é um arquivo `.grz`, ou um diretório com `main.grz` quando o caso usa vários módulos. As diretivas ficam em comentários no início do arquivo de entrada.

## Pastas

- `pass/` — o programa compila e roda. Confere código de saída e saída padrão.
- `trap/` — o programa compila e termina com um trap em execução.
- `fail/` — o compilador rejeita o programa com o erro indicado.

## Diretivas

| Diretiva | Significado |
| --- | --- |
| `// expect-exit: N` | O processo termina com código `N` |
| `// expect-stdout:` | As linhas `// texto` seguintes são a saída padrão esperada, uma por linha. O bloco termina na primeira linha em branco ou que não seja comentário |
| `// expect-trap: tipo` | Código de saída 101 e a saída de erro contém `trap: tipo` |
| `// expect-error: E0000 @ L` | O compilador sai com código 1 e reporta `E0000` na linha `L` do arquivo |

Num caso de `fail/`, o compilador pode reportar erros adicionais, mas o erro esperado precisa aparecer, e o compilador C não pode ser chamado.

## Regras

- Os testes conferem código e linha do erro, nunca o texto da mensagem.
- Um teste existente não é alterado para passar. Se estiver errado, corrige-se junto com o requisito correspondente.
- Cada regra nova da linguagem entra com um caso em `pass/` e um em `fail/`.
