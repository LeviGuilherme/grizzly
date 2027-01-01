// The first two orders of 80 or more, and their sum.
struct Order {
    client: &'static str,
    total: u32,
}

fn main() {
    let orders = [
        Order { client: "Ana", total: 120 },
        Order { client: "Rui", total: 40 },
        Order { client: "Ana", total: 80 },
        Order { client: "Eva", total: 300 },
    ];
    let mut sum = 0;
    for order in orders.iter().filter(|o| o.total >= 80).take(2) { // here
        println!("{}: {}", order.client, order.total);
        sum += order.total;
    }
    println!("{sum}");
}
