// The Go version of overflow.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var n uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &n)
	var count uint8
	for i := uint32(0); i < n; i++ {
		count += 1 // defect
	}
	fmt.Println(count)
}
