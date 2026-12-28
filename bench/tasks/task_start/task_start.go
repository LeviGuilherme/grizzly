// Goroutines that do almost nothing, started and joined a thousand at a time.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
)

func count() uint32 {
	line, _ := bufio.NewReader(os.Stdin).ReadString('\n')
	n, _ := strconv.ParseUint(strings.TrimSpace(line), 10, 32)
	return uint32(n)
}

func main() {
	times := count()
	var sum atomic.Uint32
	for left := times; left > 0; {
		now := min(left, 1000)
		var group sync.WaitGroup
		for range now {
			group.Go(func() { sum.Add(1) })
		}
		group.Wait()
		left -= now
	}
	fmt.Println(sum.Load())
}
