// A function that changes what it receives.
package main

import "fmt"

func swap(a, b *uint32) {
	*a, *b = *b, *a
}

func main() {
	var left, right uint32 = 1, 2
	swap(&left, &right) // here
	fmt.Println(left, right)
}
