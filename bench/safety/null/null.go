// The Go version of null.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func find(values []uint32, target uint32) *uint32 {
	for i := range values {
		if values[i] == target {
			return &values[i]
		}
	}
	return nil
}

func main() {
	values := []uint32{10, 20, 30, 40}
	var target uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &target)
	at := find(values, target)
	fmt.Println(*at) // defect
}
