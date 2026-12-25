// The Rust version of graph.grz, with the handles written by hand over a Vec:
// a place and the number of times it was used, and a list of free places.
use std::io::{self, BufRead};

#[derive(Clone, Copy)]
struct Id {
    at: u32,
    turn: u32,
}

#[derive(Clone, Copy)]
struct Node {
    value: u32,
    left: Option<Id>,
    right: Option<Id>,
}

struct Slot {
    turn: u32,
    node: Option<Node>,
}

struct Nodes {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

impl Nodes {
    fn add(&mut self, node: Node) -> Id {
        if let Some(at) = self.free.pop() {
            let slot = &mut self.slots[at as usize];
            slot.node = Some(node);
            return Id { at, turn: slot.turn };
        }
        let at = self.slots.len() as u32;
        self.slots.push(Slot {
            turn: 1,
            node: Some(node),
        });
        Id { at, turn: 1 }
    }

    fn find(&self, id: Id) -> Option<&Node> {
        let slot = &self.slots[id.at as usize];
        if slot.turn != id.turn {
            return None;
        }
        slot.node.as_ref()
    }

    fn remove(&mut self, id: Id) -> Option<Node> {
        let slot = &mut self.slots[id.at as usize];
        if slot.turn != id.turn {
            return None;
        }
        let node = slot.node.take()?;
        slot.turn = slot.turn.wrapping_add(1);
        self.free.push(id.at);
        Some(node)
    }

    fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }
}

struct Seen {
    sum: u64,
    lost: u64,
}

fn walk(nodes: &Nodes, made: &[Option<Id>], seen: &mut Seen) {
    for start in &made[800..1000] {
        let mut at = *start;
        while let Some(id) = at {
            match nodes.find(id) {
                Some(node) => {
                    seen.sum += node.value as u64;
                    at = if node.value % 2 == 0 {
                        node.left
                    } else {
                        node.right
                    };
                }
                None => {
                    seen.lost += 1;
                    break;
                }
            }
        }
    }
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut nodes = Nodes {
        slots: Vec::new(),
        free: Vec::new(),
    };
    let mut made: [Option<Id>; 1000] = [None; 1000];
    let mut seen = Seen { sum: 0, lost: 0 };
    let mut seed: u32 = 1;
    for round in 0..rounds {
        for i in 0..made.len() {
            let mut node = Node {
                value: (i as u32).wrapping_mul(7).wrapping_add(round),
                left: None,
                right: None,
            };
            if i > 0 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                node.left = made[(seed >> 16) as usize % i];
                node.right = made[(seed & 0xffff) as usize % i];
            }
            made[i] = Some(nodes.add(node));
        }
        walk(&nodes, &made, &mut seen);
        for i in (0..made.len()).step_by(3) {
            if let Some(node) = made[i].and_then(|id| nodes.remove(id)) {
                seen.sum += node.value as u64;
            }
        }
        walk(&nodes, &made, &mut seen);
        for link in &made {
            if let Some(id) = link {
                if nodes.remove(*id).is_none() {
                    seen.lost += 1;
                }
            }
        }
    }
    println!("{} {} {}", seen.sum, seen.lost, nodes.len());
}
