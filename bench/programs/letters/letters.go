// The Go version of letters.grz, with the range over a string.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

const line = "The bear sleeps. O urso não dorme à noite. L’ours dort là. 熊在森林里睡觉。クマは眠る。 😀 "

func main() {
	text := strings.Repeat(line, 8000)
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var sum, others uint64
	for round := uint32(0); round < rounds; round++ {
		for _, r := range text {
			if r > '~' {
				others++
			}
			sum += uint64(uint32(r) ^ round)
		}
	}
	fmt.Println(others, sum)
}
