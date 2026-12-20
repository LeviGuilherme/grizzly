// The Go version of text_build.grz, with a byte slice and strconv.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
)

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var line []byte
	number := make([]byte, 0, 16)
	var total uint64
	for round := uint32(0); round < rounds; round++ {
		line = line[:0]
		for i := uint32(0); i < 200; i++ {
			number = strconv.AppendUint(number[:0], uint64(i+round), 10)
			number = append(number, ',')
			line = append(line, "item "...)
			line = append(line, number...)
		}
		total += uint64(len(line))
	}
	fmt.Println(total, len(line))
}
