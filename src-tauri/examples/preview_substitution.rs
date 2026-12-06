use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    context: ftag_editor::discipline::Captured,
    choice: Option<ftag_editor::substitution_decisions::Choice>,
    team: Option<u8>,
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let i: Input = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let value = if let Some(choice) = i.choice {
        serde_json::to_value(ftag_editor::substitution_decisions::preview(
            &i.scene, &i.context, &choice,
        )?)
    } else {
        serde_json::to_value(ftag_editor::substitution_decisions::options(
            &i.scene,
            &i.context,
            i.team.ok_or("Missing team")?,
        )?)
    }
    .map_err(|e| e.to_string())?;
    println!("{}", value);
    Ok(())
}
