// The Go version of div_zero.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var parts uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &parts)
	fmt.Println(100 / parts) // defect
}
