use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    snapshot: ftag_editor::draw_forecast::Snapshot,
    penalty: ftag_editor::penalty_advice::State,
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let i: Input = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let advice = ftag_editor::penalty_advice::recommend(&i.scene, &i.snapshot, &i.penalty)?;
    println!(
        "{}",
        serde_json::to_string(&advice).map_err(|e| e.to_string())?
    );
    Ok(())
}
