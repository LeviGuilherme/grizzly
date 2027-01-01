// A pointer into a slice that grows, and may move its elements.
package main

import "fmt"

func main() {
	values := []uint32{0, 1, 2, 3}
	first := &values[0]
	values = append(values, 4) // defect
	*first = 10                // defect
	fmt.Println(values[0])
}
