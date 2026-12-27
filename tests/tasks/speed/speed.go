// The same work as speed.grz: `speed <what> <times>` (tests/tasks/speed.py).
package main

import (
	"os"
	"strconv"
	"sync"
	"time"
)

func echo(input <-chan uint32, output chan<- uint32) {
	for v := range input {
		output <- v
	}
}

func ping(times uint32) {
	there, back := make(chan uint32, 1), make(chan uint32, 1)
	var group sync.WaitGroup
	group.Go(func() { echo(there, back) })
	for i := range times {
		there <- i
		if _, ok := <-back; !ok {
			panic("closed")
		}
	}
	close(there)
	group.Wait()
}

func start(times uint32) {
	for range times / 10_000 {
		var group sync.WaitGroup
		for range 10_000 {
			group.Go(func() {})
		}
		group.Wait()
	}
}

func stream(times uint32) {
	channel := make(chan uint32, 64)
	var group sync.WaitGroup
	group.Go(func() {
		for v := range channel {
			if v == ^uint32(0) {
				panic("the last one")
			}
		}
	})
	for i := range times {
		channel <- i
	}
	close(channel)
	group.Wait()
}

func asleep(times uint32) {
	var group sync.WaitGroup
	for range times {
		group.Go(func() { time.Sleep(500 * time.Millisecond) })
	}
	group.Wait()
}

func main() {
	n, err := strconv.ParseUint(os.Args[2], 10, 32)
	if err != nil {
		panic(err)
	}
	times := uint32(n)
	switch os.Args[1] {
	case "ping":
		ping(times)
	case "start":
		start(times)
	case "stream":
		stream(times)
	case "asleep":
		asleep(times)
	default:
		panic("ping, start, stream or asleep")
	}
}
