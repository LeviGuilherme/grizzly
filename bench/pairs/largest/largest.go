// One function for every type that has an order.
package main

import (
	"cmp"
	"fmt"
)

func largest[T cmp.Ordered](values []T) T { // here
	best := values[0]
	for _, value := range values {
		if value > best {
			best = value
		}
	}
	return best
}

func main() {
	counts := []uint32{3, 9, 4}
	prices := []float64{2.5, 1.5}
	fmt.Println(largest(counts), largest(prices))
}
