// A goroutine that makes numbers, and another that adds them.
package main

import "fmt"

func main() {
	squares := make(chan uint32, 4)
	go func() {
		defer close(squares)
		for n := uint32(1); n < 5; n++ {
			squares <- n * n
		}
	}()
	var total uint32
	for square := range squares { // here
		total += square
	}
	fmt.Println(total)
}
