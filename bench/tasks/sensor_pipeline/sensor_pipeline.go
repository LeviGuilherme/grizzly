// The program of Chapter 25 of the book without its waits: two sensors, a
// channel and a limit of time that never comes.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
	"strings"
	"sync"
	"time"
)

func count() uint32 {
	line, _ := bufio.NewReader(os.Stdin).ReadString('\n')
	n, _ := strconv.ParseUint(strings.TrimSpace(line), 10, 32)
	return uint32(n)
}

type reading struct {
	place string
	value int32
}

func sensor(place string, samples []int32, times uint32, output chan<- reading) {
	for i := range int(times) {
		output <- reading{place, samples[i%len(samples)]}
	}
}

func main() {
	times := count()
	readings := make(chan reading, 4)
	var workers sync.WaitGroup
	workers.Go(func() { sensor("indoor", []int32{21, 22, 22, 23}, times, readings) })
	workers.Go(func() { sensor("outdoor", []int32{9, 8, 35, 8}, times, readings) })
	go func() {
		workers.Wait()
		close(readings)
	}()

	limit := time.After(time.Hour)
	var seen, high, inside uint32
loop:
	for {
		select {
		case r, ok := <-readings:
			if !ok {
				break loop
			}
			seen++
			if r.value > 30 {
				high++
			}
			if r.place == "indoor" {
				inside++
			}
		case <-limit:
			break loop
		}
	}
	fmt.Printf("%d readings, %d indoor, %d above 30\n", seen, inside, high)
}
