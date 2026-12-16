// The Go version of registry.grz, with a slice of entries.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
)

type Entry struct {
	name  string
	calls uint32
}

func main() {
	scanner := bufio.NewScanner(os.Stdin)
	tools := make([]Entry, 0, 32)
	for scanner.Scan() {
		name := scanner.Text()
		if name == "" {
			break
		}
		if !scanner.Scan() {
			break
		}
		n, _ := strconv.ParseUint(scanner.Text(), 10, 32)
		calls := uint32(n)
		found := false
		for i := range tools {
			if tools[i].name == name {
				tools[i].calls += calls
				found = true
				break
			}
		}
		if found {
			continue
		}
		if len(name) > 16 {
			fmt.Printf("nome longo demais: %s\n", name)
			continue
		}
		if len(tools) == 32 {
			fmt.Printf("registro cheio, %s ficou de fora\n", name)
			break
		}
		tools = append(tools, Entry{name, calls})
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	var total uint32
	for _, tool := range tools {
		fmt.Fprintf(out, "%s: %d\n", tool.name, tool.calls)
		total += tool.calls
	}
	fmt.Fprintf(out, "%d ferramentas, %d chamadas\n", len(tools), total)
}
