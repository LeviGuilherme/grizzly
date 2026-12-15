// The Go version of ring_buffer.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

type Ring struct {
	data  [8]uint8
	head  int
	count int
}

func (ring *Ring) push(value uint8) bool {
	if ring.count == len(ring.data) {
		return false
	}
	tail := (ring.head + ring.count) % len(ring.data)
	ring.data[tail] = value
	ring.count++
	return true
}

func (ring *Ring) pop(value *uint8) bool {
	if ring.count == 0 {
		return false
	}
	*value = ring.data[ring.head]
	ring.head = (ring.head + 1) % len(ring.data)
	ring.count--
	return true
}

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var ring Ring
	var byte_ uint8 = 1
	var taken uint8
	var lost uint32
	var sum uint64
	for round := uint32(0); round < rounds; round++ {
		for i := 0; i < 3; i++ {
			if !ring.push(byte_) {
				lost++
			}
			byte_++
		}
		for i := 0; i < 2; i++ {
			if ring.pop(&taken) {
				sum += uint64(taken)
			}
		}
	}
	fmt.Println(sum, lost)
}
