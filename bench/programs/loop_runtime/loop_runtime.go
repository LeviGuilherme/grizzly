// The Go version of loop_runtime.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var values [1024]uint32
	var order [1024]int
	for i := range values {
		values[i] = uint32(i) * 2654435761
		order[i] = (i * 389) % len(values)
	}
	var sum uint64
	for round := uint32(0); round < rounds; round++ {
		for i := range order {
			sum += uint64(values[order[i]])
		}
	}
	fmt.Println(sum)
}
