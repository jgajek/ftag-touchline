//! Full top/ordinary repair dry run; never executes native game code.
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    draw_snapshot: ftag_editor::draw_forecast::Snapshot,
    contact_context: ftag_editor::discipline::Captured,
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let mut input: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut rng = input.draw_snapshot.generator;
    let start = rng.index;
    let mut raw = vec![];
    let mut teams = vec![];
    for side in 0..2 {
        let opponent = input.contact_context.restarts[1 - side]
            .roster
            .as_ref()
            .ok_or("Missing opponent roster")?
            .clone();
        let roster = input.contact_context.restarts[side]
            .roster
            .as_mut()
            .ok_or("Missing roster")?;
        let options = ftag_editor::roster::FormationRepair {
            use_top: true,
            sticky: roster.profile,
            threshold: None,
        };
        let result = ftag_editor::formation_repair::repair(
            roster,
            Some(&opponent),
            options,
            None,
            None,
            &mut rng,
            &mut raw,
        )?;
        teams.push(serde_json::json!({"side":side,"nationality":roster.nationality,"repair":result,"players":roster.players}));
    }
    println!(
        "{}",
        serde_json::json!({"mode":"top_and_ordinary_repair_with_captured_context","native_repair_not_executed":true,"start_index":start,"next_index":rng.index,"raw":raw,"teams":teams})
    );
    Ok(())
}
