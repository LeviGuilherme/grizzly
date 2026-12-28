// One producer and four workers: each value takes about half a microsecond of
// work, and the workers send what they found to main.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
	"strings"
	"sync"
)

func count() uint32 {
	line, _ := bufio.NewReader(os.Stdin).ReadString('\n')
	n, _ := strconv.ParseUint(strings.TrimSpace(line), 10, 32)
	return uint32(n)
}

func worker(input <-chan uint32, output chan<- uint32) {
	var found uint32
	for v := range input {
		x := v | 1
		for range 256 {
			x ^= x << 13
			x ^= x >> 17
			x ^= x << 5
		}
		if x%3 == 0 {
			found++
		}
	}
	output <- found
}

func main() {
	times := count()
	values, results := make(chan uint32, 64), make(chan uint32, 4)
	var group sync.WaitGroup
	group.Go(func() {
		for i := range times {
			values <- i
		}
		close(values)
	})
	for range 4 {
		group.Go(func() { worker(values, results) })
	}
	group.Wait()
	close(results)
	var sum uint32
	for n := range results {
		sum += n
	}
	fmt.Println(sum)
}
