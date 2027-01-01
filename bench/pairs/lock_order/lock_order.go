// Two locks, taken in one order here and in the other there.
package main

import (
	"fmt"
	"sync"
)

func main() {
	var savings, checking sync.Mutex
	moved := 0
	move := func(from, to *sync.Mutex) {
		from.Lock()
		defer from.Unlock()
		to.Lock() // defect
		defer to.Unlock()
		moved++
	}
	var group sync.WaitGroup
	group.Go(func() { move(&savings, &checking) })
	group.Go(func() { move(&checking, &savings) })
	group.Wait()
	fmt.Println(moved)
}
