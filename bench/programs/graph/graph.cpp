// The C++ version of graph.grz, with the handles written by hand over a
// std::vector: a place and the number of times it was used.
#include <array>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <optional>
#include <vector>

struct Id {
    std::uint32_t at;
    std::uint32_t turn;
};

struct Node {
    std::uint32_t value;
    std::optional<Id> left;
    std::optional<Id> right;
};

class Nodes {
public:
    Id add(const Node &node) {
        if (!free_.empty()) {
            std::uint32_t at = free_.back();
            free_.pop_back();
            slots_[at].node = node;
            return {at, slots_[at].turn};
        }
        slots_.push_back({node, 1});
        return {static_cast<std::uint32_t>(slots_.size() - 1), 1};
    }

    const Node *find(Id id) const {
        const Slot &slot = slots_[id.at];
        return slot.turn == id.turn ? &slot.node : nullptr;
    }

    std::optional<Node> remove(Id id) {
        Slot &slot = slots_[id.at];
        if (slot.turn != id.turn) {
            return std::nullopt;
        }
        slot.turn++;
        free_.push_back(id.at);
        return slot.node;
    }

    std::size_t size() const { return slots_.size() - free_.size(); }

private:
    struct Slot {
        Node node;
        std::uint32_t turn;
    };
    std::vector<Slot> slots_;
    std::vector<std::uint32_t> free_;
};

struct Seen {
    std::uint64_t sum = 0;
    std::uint64_t lost = 0;
};

using Made = std::array<std::optional<Id>, 1000>;

static void walk(const Nodes &nodes, const Made &made, Seen &seen) {
    for (std::size_t i = 800; i < made.size(); i++) {
        std::optional<Id> at = made[i];
        while (at) {
            const Node *node = nodes.find(*at);
            if (node == nullptr) {
                seen.lost++;
                break;
            }
            seen.sum += node->value;
            at = node->value % 2 == 0 ? node->left : node->right;
        }
    }
}

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    Nodes nodes;
    Made made{};
    Seen seen;
    std::uint32_t seed = 1;
    for (std::uint32_t round = 0; round < rounds; round++) {
        for (std::uint32_t i = 0; i < made.size(); i++) {
            Node node{i * 7 + round, std::nullopt, std::nullopt};
            if (i > 0) {
                seed = seed * 1664525 + 1013904223;
                node.left = made[(seed >> 16) % i];
                node.right = made[(seed & 0xffff) % i];
            }
            made[i] = nodes.add(node);
        }
        walk(nodes, made, seen);
        for (std::size_t i = 0; i < made.size(); i += 3) {
            if (made[i]) {
                if (auto node = nodes.remove(*made[i])) {
                    seen.sum += node->value;
                }
            }
        }
        walk(nodes, made, seen);
        for (const auto &link : made) {
            if (link && !nodes.remove(*link)) {
                seen.lost++;
            }
        }
    }
    std::cout << seen.sum << ' ' << seen.lost << ' ' << nodes.size() << '\n';
    return 0;
}
