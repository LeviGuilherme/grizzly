// A function that stops at the first error and passes it on.
package main

import "fmt"

func half(n uint32) (uint32, error) {
	if n%2 == 1 {
		return 0, fmt.Errorf("%d is odd", n)
	}
	return n / 2, nil
}

func quarter(n uint32) (uint32, error) {
	h, err := half(n)
	if err != nil { // here
		return 0, err // here
	}
	return half(h)
}

func main() {
	for _, n := range []uint32{12, 6} {
		if q, err := quarter(n); err != nil {
			fmt.Println(err)
		} else {
			fmt.Println(q)
		}
	}
}
