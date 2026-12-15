// The Go version of many_errors.grz.
package main

import "fmt"

func parse() uint32 {
	var n uint32 = "ten" // defect
	return n
}

func scale(n uint32) uint32 {
	return n * factor // defect
}

func half(n uint32) uint32 {
	return // defect
}

func main() {
	fmt.Println(half(scale(parse())))
}
