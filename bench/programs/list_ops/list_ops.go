// The Go version of list_ops.grz, with a slice.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var list []uint32
	var sum uint64
	for round := uint32(0); round < rounds; round++ {
		list = list[:0]
		for i := uint32(0); i < 1000; i++ {
			list = append(list, i*7+round)
		}
		for i := 0; i < len(list); i++ {
			sum += uint64(list[i])
		}
		for k := 0; k < 10; k++ {
			at := len(list) / 2
			sum += uint64(list[at])
			list = append(list[:at], list[at+1:]...)
		}
	}
	fmt.Println(sum, len(list))
}
