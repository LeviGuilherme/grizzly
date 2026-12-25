// The Go version of text_parts.grz, with the package strings.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

func main() {
	in := bufio.NewScanner(os.Stdin)
	number := func() int {
		n := 0
		in.Scan()
		fmt.Sscan(in.Text(), &n)
		return n
	}
	rounds := number()
	lines := number()
	var settings strings.Builder
	for i := 0; i < lines && in.Scan(); i++ {
		settings.WriteString(in.Text())
		settings.WriteByte('\n')
	}

	names, found, words, parts, total := 0, 0, 0, 0, 0
	for round := 0; round < rounds; round++ {
		for raw := range strings.Lines(settings.String()) {
			line := strings.TrimSpace(raw)
			if line == "" || strings.HasPrefix(line, "#") {
				continue
			}
			if at := strings.Index(line, "="); at >= 0 {
				key := strings.TrimSpace(line[:at])
				value := strings.TrimSpace(line[at+1:])
				names += len(key)
				if strings.Contains(value, "cidade") {
					found++
				}
				for range strings.FieldsSeq(value) {
					words++
				}
				for part := range strings.SplitSeq(value, ",") {
					parts += len(strings.TrimSpace(part))
				}
				text := strings.ReplaceAll(value, " de ", " da antiga ")
				total += len(text)
			}
		}
	}
	fmt.Println(names, found, words, parts, total)
}
