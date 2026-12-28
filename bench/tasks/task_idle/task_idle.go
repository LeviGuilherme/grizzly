// Many goroutines asleep at once: what counts is the memory. All of them sleep
// for half a second, so the time says little.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

func count() uint32 {
	line, _ := bufio.NewReader(os.Stdin).ReadString('\n')
	n, _ := strconv.ParseUint(strings.TrimSpace(line), 10, 32)
	return uint32(n)
}

func main() {
	times := count()
	var awake atomic.Uint32
	var group sync.WaitGroup
	for range times {
		group.Go(func() {
			time.Sleep(500 * time.Millisecond)
			awake.Add(1)
		})
	}
	group.Wait()
	fmt.Println(awake.Load())
}
