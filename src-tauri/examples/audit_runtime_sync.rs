//! Read-only replay-state overlay audit. Does not execute native load_replace.
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    contact_context: ftag_editor::discipline::Captured,
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let mut input: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let before = input.contact_context.clone();
    input.contact_context.synchronize_roster(&input.scene)?;
    let mut count = 0;
    for side in 0..2 {
        let old = before.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing native roster")?;
        let new = input.contact_context.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing synced roster")?;
        for (old, new) in old.active.iter().zip(&new.active) {
            let old = old.runtime.as_ref().ok_or("Missing captured runtime")?;
            let new = new.runtime.as_ref().ok_or("Missing synced runtime")?;
            let expected = serde_json::to_value(old).map_err(|e| e.to_string())?;
            let actual = serde_json::to_value(new).map_err(|e| e.to_string())?;
            if expected != actual {
                return Err(format!(
                    "Unchanged native sync differs: expected={expected} actual={actual}"
                ));
            }
            count += 1;
        }
    }
    if count == 0 {
        return Err("No captured runtimes compared".into());
    }
    println!(
        "{}",
        serde_json::json!({"players_compared":count,"unchanged_runtime_overlay_exact":true,"native_reload_executed":false})
    );
    Ok(())
}
