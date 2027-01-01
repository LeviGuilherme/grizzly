// A function that returns a slice of its own array: the array stays alive.
package main

import "fmt"

func squares() []uint32 {
	values := [4]uint32{0, 1, 4, 9}
	return values[:] // here
}

func main() {
	found := squares()
	fmt.Println(found[3])
}
