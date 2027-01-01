// The Go version of vector_dot.grz. Go has no vectors, so the lanes are an
// array.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func dot(a, b []float32) float32 {
	var t [8]float32
	b = b[:len(a)]
	for i := 0; i+8 <= len(a); i += 8 {
		x, y := a[i:i+8], b[i:i+8]
		t[0] += x[0] * y[0]
		t[1] += x[1] * y[1]
		t[2] += x[2] * y[2]
		t[3] += x[3] * y[3]
		t[4] += x[4] * y[4]
		t[5] += x[5] * y[5]
		t[6] += x[6] * y[6]
		t[7] += x[7] * y[7]
	}
	return ((t[0] + t[4]) + (t[2] + t[6])) + ((t[1] + t[5]) + (t[3] + t[7]))
}

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	var a, b [4096]float32
	for i := range a {
		a[i] = float32(i % 7)
		b[i] = float32(i % 5)
	}
	var sum float64
	for round := uint32(0); round < rounds; round++ {
		a[round%4096] = float32(round % 9)
		sum += float64(dot(a[:], b[:]))
	}
	fmt.Println(int64(sum))
}
