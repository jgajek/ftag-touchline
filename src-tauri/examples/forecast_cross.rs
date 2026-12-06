use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    snapshot: ftag_editor::draw_forecast::Snapshot,
    scene: ftag_editor::play_calculator::Scene,
    context: Option<ftag_editor::discipline::Captured>,
}
fn main() -> Result<(), String> {
    let mut s = String::new();
    io::stdin()
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    let i: Input = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&ftag_editor::crossing::forecast_with_context(
            &i.scene,
            &i.snapshot,
            i.context.as_ref()
        )?)
        .unwrap()
    );
    Ok(())
}
