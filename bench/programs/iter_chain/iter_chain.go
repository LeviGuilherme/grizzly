// The Go version of iter_chain.grz: the same steps in one loop, which is how
// Go programs write them.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var data [4096]uint32
	seed := uint32(1)
	for i := range data {
		seed = seed*1664525 + 1013904223
		data[i] = seed >> 16
	}
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var sum uint64
	for round := uint32(0); round < rounds; round++ {
		limit := round % 32768
		skip, left := 8, 2000
		for _, x := range data {
			if left == 0 {
				break
			}
			if x <= limit {
				continue
			}
			if skip > 0 {
				skip--
				continue
			}
			sum += uint64(x ^ round)
			left--
		}
	}
	fmt.Println(sum)
}
