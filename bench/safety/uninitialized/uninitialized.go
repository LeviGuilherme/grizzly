// The Go version of uninitialized.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var n uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &n)
	var total uint32 // defect
	if n > 10 {
		total = n
	}
	fmt.Println(total) // defect
}
