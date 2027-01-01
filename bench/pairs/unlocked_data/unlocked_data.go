// A number with a lock, changed once without it.
package main

import (
	"fmt"
	"sync"
)

func main() {
	var lock sync.Mutex
	var total uint64
	var group sync.WaitGroup
	for range 2 {
		group.Go(func() {
			lock.Lock()
			defer lock.Unlock()
			total++
		})
	}
	total++ // defect
	group.Wait()
	fmt.Println(total)
}
