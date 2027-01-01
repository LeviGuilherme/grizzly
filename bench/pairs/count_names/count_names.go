// How many times each name appears, in the order of the alphabet.
package main

import (
	"fmt"
	"maps"
	"slices"
)

func main() {
	names := []string{"Ana", "Eva", "Ana", "Rui"}
	times := map[string]int{}
	for _, name := range names {
		times[name]++ // here
	}
	for _, name := range slices.Sorted(maps.Keys(times)) {
		fmt.Printf("%s: %d\n", name, times[name])
	}
}
