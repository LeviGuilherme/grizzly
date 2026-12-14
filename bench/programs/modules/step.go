// The step of hailstone, in its own file of the package.
package main

func next(n uint64) uint64 {
	if n%2 == 0 {
		return n / 2
	}
	return 3*n + 1
}
