use std::io::{self, Read};
fn main() -> Result<(), String> {
    let mut s = String::new();
    io::stdin()
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    let scene = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&ftag_editor::play_calculator::calculate(&scene)?).unwrap()
    );
    Ok(())
}
