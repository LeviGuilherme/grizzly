// A call that fails, and nobody looks at the answer.
package main

import (
	"errors"
	"fmt"
)

func save(value uint32) error {
	if value > 100 {
		return errors.New("too big")
	}
	fmt.Println("saved", value)
	return nil
}

func main() {
	save(300) // defect
	fmt.Println("done")
}
