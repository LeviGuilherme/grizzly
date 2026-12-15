// The Go version of narrowing.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var n uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &n)
	var low uint8 = n // defect
	fmt.Println(low)
}
