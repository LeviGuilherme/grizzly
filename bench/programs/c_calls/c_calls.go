// The Go version of src/main.grz.
package main

// #include "part.h"
import "C"

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	var count uint32
	fmt.Fscan(bufio.NewReader(os.Stdin), &count)
	state := C.uint32_t(1)
	for i := uint32(0); i < count; i++ {
		state = C.part_step(state, C.uint32_t(i))
	}
	fmt.Println(uint32(state))
}
