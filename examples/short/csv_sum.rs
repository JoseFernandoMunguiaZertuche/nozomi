// Rust reads the file with `?` and parses the field with `parse`.
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = fs::read_to_string("sales.csv")?;
    let mut total: u64 = 0;
    for line in text.lines().skip(1) {
        let amount = line.split(',').nth(1).ok_or("row without an amount")?;
        total += amount.parse::<u64>()?;
    }
    println!("Total: {total}");
    Ok(())
}
