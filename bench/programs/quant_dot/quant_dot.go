// The Go version of quant_dot.grz.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func dot(a, b []int8) int32 {
	var sum int32
	b = b[:len(a)]
	for i, x := range a {
		sum += int32(x) * int32(b[i])
	}
	return sum
}

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var a, b [4096]int8
	for i := range a {
		a[i] = int8(i * 37)
		b[i] = int8(i * 11)
	}
	var sum int64
	for round := uint32(0); round < rounds; round++ {
		a[round%4096] = int8(round)
		sum += int64(dot(a[:], b[:]))
	}
	fmt.Println(sum)
}
