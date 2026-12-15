// The Go version of modules: hailstone with its step in step.go.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var limit uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &limit)
	var total uint64
	for start := uint32(1); start < limit; start++ {
		n := uint64(start)
		for n != 1 {
			n = next(n)
			total++
		}
	}
	fmt.Println(total)
}
