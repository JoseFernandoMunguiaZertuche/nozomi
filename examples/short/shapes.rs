// The same trait, struct with a method and generic function in Rust.
trait Area {
    fn area(&self) -> u32;
}

struct Square {
    side: u32,
}

impl Square {
    fn grow(&mut self) {
        self.side += 1;
    }
}

impl Area for Square {
    fn area(&self) -> u32 {
        self.side * self.side
    }
}

fn describe<T: Area>(shape: &T) {
    println!("area: {}", shape.area());
}

fn main() {
    let mut square = Square { side: 3 };
    square.grow();
    describe(&square);
}
