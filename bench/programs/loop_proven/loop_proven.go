// The Go version of loop_proven.grz.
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
	for i := range values {
		values[i] = uint32(i) * 2654435761
	}
	var sum uint64
	for round := uint32(0); round < rounds; round++ {
		for i := range values {
			sum += uint64(values[i])
		}
	}
	fmt.Println(sum)
}
