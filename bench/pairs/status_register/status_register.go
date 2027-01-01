// Two counts inside one 32 bit value of the hardware: bits 0 to 9, and 16 to 25.
package main

import "fmt"

type Status uint32

func (s Status) Received() uint32 { return uint32(s) & 0x3FF }       // here
func (s Status) Waiting() uint32  { return uint32(s) >> 16 & 0x3FF } // here

func (s *Status) SetWaiting(value uint32) {
	*s = *s&^(0x3FF<<16) | Status(value&0x3FF)<<16 // here
}

func main() {
	status := Status(0x00050025)
	fmt.Println(status.Received(), status.Waiting())
	status.SetWaiting(6)
	fmt.Println(status.Received(), status.Waiting())
}
