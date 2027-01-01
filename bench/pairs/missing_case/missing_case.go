// A new state that one switch does not know.
package main

import "fmt"

type State int

const (
	Waiting State = iota
	Running
	Stopped
)

func nameOf(state State) string {
	switch state { // defect
	case Waiting:
		return "waiting"
	case Running:
		return "running"
	}
	return ""
}

func main() {
	fmt.Println(nameOf(Stopped))
}
