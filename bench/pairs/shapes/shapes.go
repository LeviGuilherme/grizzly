// A value that is one of several things, each with its own data.
package main

import "fmt"

type Shape interface{ area() float64 }

type Circle struct{ radius float64 }
type Box struct{ width, height float64 }

func (c Circle) area() float64 { return 3.14 * c.radius * c.radius } // here
func (b Box) area() float64    { return b.width * b.height }        // here

func main() {
	shapes := []Shape{Circle{1.0}, Box{2.5, 3.0}}
	for _, shape := range shapes {
		fmt.Println(shape.area())
	}
}
