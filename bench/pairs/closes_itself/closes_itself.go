// A resource released on every way out of a function, if `defer` is written.
package main

import "fmt"

type Door struct{ id uint32 }

func (d Door) Close() {
	fmt.Println("close", d.id)
}

func visit(id uint32, leaveEarly bool) {
	door := Door{id}
	defer door.Close() // here
	if leaveEarly {
		return
	}
	fmt.Println("visit", door.id)
}

func main() {
	visit(1, true)
	visit(2, false)
}
