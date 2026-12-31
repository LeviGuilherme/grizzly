// The Go version of src/main.grz.
package main

// #include "part.h"
import "C"

import (
	"bufio"
	"fmt"
	"os"
)

//export bench_step
func bench_step(state, value C.uint32_t) C.uint32_t {
	return state*31 + value
}

func main() {
	var count uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &count)
	fmt.Println(uint32(C.part_walk(C.uint32_t(count))))
}
