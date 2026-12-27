// The same work as speed.grz: `speed <what> <times>` (tests/tasks/speed.py).
package main

import (
	"os"
	"strconv"
	"sync"
	"sync/atomic"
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

func lock(times uint32) {
	var m sync.Mutex
	var count uint32
	for range times {
		m.Lock()
		count++
		m.Unlock()
	}
	if count != times {
		panic("a lock that does not protect")
	}
}

func contend(times uint32) {
	var m sync.Mutex
	var count uint32
	var group sync.WaitGroup
	for range 4 {
		group.Go(func() {
			for range times / 4 {
				m.Lock()
				count++
				m.Unlock()
			}
		})
	}
	group.Wait()
	if count != times {
		panic("a lock that does not protect")
	}
}

func add(times uint32) {
	var count atomic.Uint32
	for range times {
		count.Add(1)
	}
	if count.Load() != times {
		panic("a sum that was lost")
	}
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
	case "lock":
		lock(times)
	case "contend":
		contend(times)
	case "add":
		add(times)
	default:
		panic("what is measured comes first")
	}
}
