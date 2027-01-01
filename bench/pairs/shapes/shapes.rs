// A value that is one of several things, each with its own data.
enum Shape {
    Circle { radius: f64 },
    Box { width: f64, height: f64 },
}

fn area(shape: &Shape) -> f64 {
    match shape {
        Shape::Circle { radius } => 3.14 * radius * radius, // here
        Shape::Box { width, height } => width * height, // here
    }
}

fn main() {
    let shapes = [Shape::Circle { radius: 1.0 }, Shape::Box { width: 2.5, height: 3.0 }];
    for shape in &shapes {
        println!("{}", area(shape));
    }
}
