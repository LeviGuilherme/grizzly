// A value that goes and comes between two goroutines.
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

// echo answers each value with the next one.
func echo(input <-chan uint32, output chan<- uint32) {
	for v := range input {
		output <- v + 1
	}
}

func main() {
	times := count()
	there, back := make(chan uint32, 1), make(chan uint32, 1)
	var group sync.WaitGroup
	group.Go(func() { echo(there, back) })
	var sum uint64
	for i := range times {
		there <- i
		sum += uint64(<-back)
	}
	close(there)
	group.Wait()
	fmt.Println(sum)
}
