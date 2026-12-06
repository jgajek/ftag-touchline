use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    context: ftag_editor::discipline::Captured,
    choice: ftag_editor::restart_decisions::Choice,
    #[serde(default)]
    snapshot: Option<ftag_editor::draw_forecast::Snapshot>,
}
fn main() -> Result<(), String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let i: Input = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&ftag_editor::restart_decisions::preview_with_snapshot(
            &i.scene,
            &i.context,
            &i.choice,
            i.snapshot.as_ref()
        )?)
        .map_err(|e| e.to_string())?
    );
    Ok(())
}
