// The Go version of graph.grz, with the handles written by hand over a slice:
// a place and the number of times it was used; turn 0 is no node.
package main

import (
	"bufio"
	"fmt"
	"os"
)

type id struct {
	at   uint32
	turn uint32
}

type node struct {
	value uint32
	left  id
	right id
}

type slot struct {
	node node
	turn uint32
}

type nodes struct {
	slots []slot
	free  []uint32
}

func (n *nodes) add(value node) id {
	if len(n.free) > 0 {
		at := n.free[len(n.free)-1]
		n.free = n.free[:len(n.free)-1]
		n.slots[at].node = value
		return id{at, n.slots[at].turn}
	}
	n.slots = append(n.slots, slot{value, 1})
	return id{uint32(len(n.slots) - 1), 1}
}

func (n *nodes) find(i id) *node {
	s := &n.slots[i.at]
	if s.turn != i.turn {
		return nil
	}
	return &s.node
}

func (n *nodes) remove(i id) (node, bool) {
	s := &n.slots[i.at]
	if s.turn != i.turn {
		return node{}, false
	}
	s.turn++
	n.free = append(n.free, i.at)
	return s.node, true
}

type seen struct {
	sum  uint64
	lost uint64
}

func walk(n *nodes, made []id, s *seen) {
	for _, at := range made[800:1000] {
		for at.turn != 0 {
			found := n.find(at)
			if found == nil {
				s.lost++
				break
			}
			s.sum += uint64(found.value)
			if found.value%2 == 0 {
				at = found.left
			} else {
				at = found.right
			}
		}
	}
}

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var n nodes
	var s seen
	made := make([]id, 1000)
	seed := uint32(1)
	for round := uint32(0); round < rounds; round++ {
		for i := range made {
			value := node{value: uint32(i)*7 + round}
			if i > 0 {
				seed = seed*1664525 + 1013904223
				value.left = made[int(seed>>16)%i]
				value.right = made[int(seed&0xffff)%i]
			}
			made[i] = n.add(value)
		}
		walk(&n, made, &s)
		for i := 0; i < len(made); i += 3 {
			if gone, ok := n.remove(made[i]); ok {
				s.sum += uint64(gone.value)
			}
		}
		walk(&n, made, &s)
		for _, link := range made {
			if _, ok := n.remove(link); !ok {
				s.lost++
			}
		}
	}
	fmt.Println(s.sum, s.lost, len(n.slots)-len(n.free))
}
