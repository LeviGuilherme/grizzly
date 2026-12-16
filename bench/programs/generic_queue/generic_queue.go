// The Go version of generic_queue.grz: one generic queue for both types.
package main

import (
	"bufio"
	"fmt"
	"os"
)

// Go has no constant parameters, so the length is a field; both capacities
// are powers of two, and a mask is what the other compilers make of `% N`.
type Queue[T any] struct {
	data  []T
	head  int
	count int
}

func newQueue[T any](n int) Queue[T] {
	return Queue[T]{data: make([]T, n)}
}

func (q *Queue[T]) push(value T) bool {
	if q.count == len(q.data) {
		return false
	}
	q.data[(q.head+q.count)&(len(q.data)-1)] = value
	q.count++
	return true
}

func (q *Queue[T]) pop() (T, bool) {
	var zero T
	if q.count == 0 {
		return zero, false
	}
	value := q.data[q.head]
	q.head = (q.head + 1) & (len(q.data) - 1)
	q.count--
	return value, true
}

func main() {
	var rounds uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &rounds)
	numbers := newQueue[uint32](8)
	bytes := newQueue[uint8](4)
	var next uint32 = 1
	var lost uint32
	var sum uint64
	for round := uint32(0); round < rounds; round++ {
		for i := 0; i < 3; i++ {
			if !numbers.push(next) {
				lost++
			}
			next += 7
		}
		for i := 0; i < 2; i++ {
			if value, ok := numbers.pop(); ok {
				sum += uint64(value)
			}
		}
		if !bytes.push(uint8((round & 255) + 1)) {
			lost++
		}
		if b, ok := bytes.pop(); ok {
			sum += uint64(b)
		}
	}
	fmt.Println(sum, lost)
}
