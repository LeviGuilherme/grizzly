// The Go version of use_after_free.grz: memory is collected, so the closest
// defect is a file written after it is closed.
package main

import "os"

func closeLog(file *os.File) {
	file.Close()
}

func main() {
	log, err := os.Create("safety.txt")
	if err != nil {
		os.Exit(1)
	}
	log.WriteString("before\n")
	closeLog(log)
	log.WriteString("after\n") // defect
}
