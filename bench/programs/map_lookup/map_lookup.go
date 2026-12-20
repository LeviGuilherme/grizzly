// The Go version of map_lookup.grz, with a map.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var sum uint64
	var missed uint32
	for round := uint32(0); round < rounds; round++ {
		m := make(map[uint32]uint32)
		for i := uint32(0); i < 5000; i++ {
			m[i*2654435761] = i + round
		}
		for i := uint32(0); i < 6000; i++ {
			if v, ok := m[i*2654435761]; ok {
				sum += uint64(v)
			} else {
				missed++
			}
		}
		for i := uint32(0); i < 10; i++ {
			k := i * 2654435761
			if v, ok := m[k]; ok {
				sum += uint64(v)
				delete(m, k)
			}
		}
		sum += uint64(len(m))
	}
	fmt.Println(sum, missed)
}
