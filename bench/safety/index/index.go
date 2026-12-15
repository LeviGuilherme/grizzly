// The Go version of index.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	values := [4]uint32{10, 20, 30, 40}
	var pos int
	fmt.Fscan(bufio.NewReader(os.Stdin), &pos)
	fmt.Println(values[pos]) // defect
}
