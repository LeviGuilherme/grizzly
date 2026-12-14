// The Go version of probe.grz, reading lines with a buffered scanner.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func countWords(text []byte) int {
	words := 0
	inside := false
	for _, b := range text {
		if b == ' ' {
			inside = false
		} else if !inside {
			inside = true
			words++
		}
	}
	return words
}

func keep(space []byte, word []byte) int {
	return copy(space, word)
}

func main() {
	scanner := bufio.NewScanner(os.Stdin)
	var last [64]byte
	lastLen := 0
	lines, words := 0, 0
	for scanner.Scan() {
		line := scanner.Bytes()
		if len(line) == 0 {
			break
		}
		if len(line) == 1 && line[0] == '!' {
			line = last[:lastLen]
		} else {
			lastLen = keep(last[:], line)
		}
		lines++
		words += countWords(line)
	}
	fmt.Println(lines, words)
}
