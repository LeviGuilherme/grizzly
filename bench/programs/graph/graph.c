/* The C version of graph.grz, with the handles written by hand: a place and
 * the number of times it was used, and a list of free places. In a
 * handle that may be missing, turn 0 is no node. */
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

struct id {
    uint32_t at;
    uint32_t turn;
};

struct node {
    uint32_t value;
    struct id left;
    struct id right;
};

struct slot {
    struct node node;
    uint32_t turn;
    uint32_t next_free;
};

struct nodes {
    struct slot *slots;
    uint32_t used;
    uint32_t cap;
    uint32_t free;
    uint32_t free_count;
};

struct seen {
    uint64_t sum;
    uint64_t lost;
};

static bool add(struct nodes *nodes, struct node node, struct id *out) {
    uint32_t at;
    if (nodes->free_count > 0) {
        at = nodes->free;
        nodes->free = nodes->slots[at].next_free;
        nodes->free_count--;
    } else {
        if (nodes->used == nodes->cap) {
            uint32_t cap = nodes->cap ? nodes->cap * 2 : 4;
            struct slot *more = realloc(nodes->slots, cap * sizeof *more);
            if (more == NULL) {
                return false;
            }
            nodes->slots = more;
            nodes->cap = cap;
        }
        at = nodes->used++;
        nodes->slots[at].turn = 1;
    }
    nodes->slots[at].node = node;
    out->at = at;
    out->turn = nodes->slots[at].turn;
    return true;
}

static const struct node *find(const struct nodes *nodes, struct id id) {
    const struct slot *slot = &nodes->slots[id.at];
    return slot->turn == id.turn ? &slot->node : NULL;
}

static bool take(struct nodes *nodes, struct id id, struct node *out) {
    struct slot *slot = &nodes->slots[id.at];
    if (slot->turn != id.turn) {
        return false;
    }
    *out = slot->node;
    slot->turn++;
    slot->next_free = nodes->free;
    nodes->free = id.at;
    nodes->free_count++;
    return true;
}

static void walk(const struct nodes *nodes, const struct id *made, struct seen *seen) {
    for (size_t i = 800; i < 1000; i++) {
        struct id at = made[i];
        while (at.turn != 0) {
            const struct node *node = find(nodes, at);
            if (node == NULL) {
                seen->lost++;
                break;
            }
            seen->sum += node->value;
            at = node->value % 2 == 0 ? node->left : node->right;
        }
    }
}

int main(void) {
    uint32_t rounds;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    struct nodes nodes = {0};
    static struct id made[1000];
    struct seen seen = {0, 0};
    uint32_t seed = 1;
    for (uint32_t round = 0; round < rounds; round++) {
        for (uint32_t i = 0; i < 1000; i++) {
            struct node node = {i * 7 + round, {0, 0}, {0, 0}};
            if (i > 0) {
                seed = seed * 1664525 + 1013904223;
                node.left = made[(seed >> 16) % i];
                node.right = made[(seed & 0xffff) % i];
            }
            if (!add(&nodes, node, &made[i])) {
                puts("sem memória");
                return 1;
            }
        }
        walk(&nodes, made, &seen);
        struct node node;
        for (size_t i = 0; i < 1000; i += 3) {
            if (take(&nodes, made[i], &node)) {
                seen.sum += node.value;
            }
        }
        walk(&nodes, made, &seen);
        for (size_t i = 0; i < 1000; i++) {
            if (!take(&nodes, made[i], &node)) {
                seen.lost++;
            }
        }
    }
    printf("%" PRIu64 " %" PRIu64 " %" PRIu32 "\n", seen.sum, seen.lost,
           nodes.used - nodes.free_count);
    free(nodes.slots);
    return 0;
}
