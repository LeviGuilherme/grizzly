// The Go version of print_heavy.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func next(n uint64) uint64 {
	if n%2 == 0 {
		return n / 2
	}
	return 3*n + 1
}

func main() {
	var limit uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &limit)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for start := uint32(1); start < limit; start++ {
		n := uint64(start)
		var steps uint32
		for n != 1 {
			n = next(n)
			steps++
		}
		fmt.Fprintln(out, start, steps)
	}
}
