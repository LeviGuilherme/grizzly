// The Go version of vector_sum.grz. Go has no vectors, and the loop is plain.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func total(a []int32) int32 {
	var sum int32
	for _, x := range a {
		sum += x
	}
	return sum
}

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var a [4096]int32
	for i := range a {
		a[i] = int32(i%1000) - 300
	}
	var sum int64
	for round := uint32(0); round < rounds; round++ {
		a[round%4096] = int32(round % 900)
		sum += int64(total(a[:]))
	}
	fmt.Println(sum)
}
