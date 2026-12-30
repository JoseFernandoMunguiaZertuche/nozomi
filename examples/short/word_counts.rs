// The Map of Nozomi keeps keys in order and has `top`; Rust's HashMap leaves the
// sorting of the counts to us.
use std::collections::HashMap;

fn main() {
    let text = "a b b c c c d d d d e e e e e";
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word).or_insert(0) += 1;
    }

    let mut entries: Vec<_> = counts.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    for (word, count) in entries.into_iter().take(5) {
        println!("{count:>3}  {word}");
    }
}
