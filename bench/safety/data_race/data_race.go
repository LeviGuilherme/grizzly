// Defect: two goroutines change the same number, and nothing puts them in order.
package main

import (
	"fmt"
	"sync"
)

func main() {
	var times uint32
	fmt.Scan(&times)
	var total uint64
	var group sync.WaitGroup
	for range 2 {
		group.Go(func() {
			for range times {
				total++ // defect
			}
		})
	}
	group.Wait()
	fmt.Println(total)
}
