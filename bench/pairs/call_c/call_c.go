// A function of the C library.
package main

// #include <stdlib.h>
import "C" // here

import "fmt"

func main() {
	distance := C.abs(-7) // here
	fmt.Println(distance)
}
