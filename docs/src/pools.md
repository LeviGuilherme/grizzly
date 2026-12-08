# Pools e handles

Estruturas com ciclos (listas duplamente ligadas, grafos, árvores com ponteiro para o pai) vivem em pools e se referem umas às outras por handle, não por referência. Há três níveis, e o programador escolhe o mais barato que serve.

| Nível | Quando usar | Custo por acesso | Handle obsoleto |
| --- | --- | --- | --- |
| 1. Pool estático sem liberação | Objetos que vivem o programa todo (tarefas, timers) | Nenhum | Impossível |
| 2. Handle dono `Own` | Um único dono por objeto | Nenhum | Impossível: liberar consome o handle |
| 3. Handle fraco `Weak` em pool com reuso | Referências cruzadas a objetos que podem ser destruídos | Uma comparação de geração | Detectado: vira trap ou `none` |

O tipo do handle pertence ao pool. `Tasks.Id` só indexa `Tasks`, não aceita aritmética e, no nível 1, é sempre válido.

```c
pool Tasks : Task[16];                   // nível 1

struct Task { u32 wake_at; Tasks.Id? next; }

void insert_sorted(inout Tasks.Id? head, Tasks.Id t) {
    Tasks.Id? prev = none;
    Tasks.Id? cur  = head;
    while (cur is some c && Tasks[c].wake_at <= Tasks[t].wake_at) {
        prev = c;
        cur  = Tasks[c].next;
    }
    Tasks[t].next = cur;
    if (prev is some p) { Tasks[p].next = t; } else { head = t; }
}
```

## Memória dinâmica fora de pools

A biblioteca oferece `Box<T>`, `List<T>` e `Arena`, todos criados a partir de um alocador passado como argumento. Uma arena pode ficar sobre um array estático, sem heap.
