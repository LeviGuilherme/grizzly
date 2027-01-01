// The first two orders of 80 or more, and their sum.
package main

import "fmt"

type Order struct {
	client string
	total  uint32
}

func main() {
	orders := []Order{{"Ana", 120}, {"Rui", 40}, {"Ana", 80}, {"Eva", 300}}
	var sum, taken uint32
	for _, order := range orders {
		if order.total < 80 { // here
			continue
		}
		fmt.Printf("%s: %d\n", order.client, order.total)
		sum += order.total
		if taken++; taken == 2 { // here
			break
		}
	}
	fmt.Println(sum)
}
