//! Replay one versioned request per line using the same library as the bindings.
use std::io::{self, BufRead};
fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        println!("{}", presentlib_sdk::contract::compile_json(&line?));
    }
    Ok(())
}
