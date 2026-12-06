//! Evaluate formation-role scores on captured campaign players without calling
//! the game. Top-club analysis/placement are intentionally separate dependencies.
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
    let input: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut rng = input.draw_snapshot.generator;
    let start = rng.index;
    let mut raw = vec![];
    let mut rows = vec![];
    for side in 0..2 {
        let roster = input.contact_context.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing native roster")?;
        let parameters = ftag_editor::formation::ScoreParameters {
            match_id: roster
                .match_id
                .clone()
                .ok_or("Missing native competition")?,
            ..Default::default()
        };
        for (id, player) in roster.players.iter().enumerate() {
            let result = ftag_editor::formation::evaluate(
                player,
                &parameters,
                ftag_editor::formation::ScoreOptions {
                    ban: true,
                    repair: true,
                    junior_preset: false,
                },
                None,
                &mut rng,
                &mut raw,
            )?;
            rows.push(serde_json::json!({"side":side,"manage_id":id,"score":result}));
        }
    }
    println!(
        "{}",
        serde_json::json!({"start_index":start,"next_index":rng.index,"raw":raw,"players":rows})
    );
    Ok(())
}
