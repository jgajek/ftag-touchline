//! Force the actual native cohort kernel on a captured unchanged lineup.
//! Does not call native code or prove scene-reference remapping/substitutions.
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
    input.contact_context.synchronize_roster(&input.scene)?;
    let time = ftag_editor::roster::time_position(
        input.contact_context.game.duration,
        input
            .contact_context
            .turn_state
            .as_ref()
            .ok_or("Missing clock")?
            .duration_base,
        45.,
    )?;
    let mut teams = vec![];
    for side in 0..2 {
        let other_score = input.contact_context.restarts[1 - side]
            .roster
            .as_ref()
            .ok_or("Missing opponent")?
            .score;
        let red_cards = input.contact_context.game.teams[side].red_cards;
        let own = input.contact_context.restarts[side]
            .roster
            .as_mut()
            .ok_or("Missing roster")?;
        own.save_team(false)?;
        own.save_replacement_backup(time)?;
        own.save_team(true)?;
        let result = ftag_editor::field_cohort::replace(
            own,
            ftag_editor::field_cohort::Options {
                side: side as u8,
                time,
                other_score,
                weather: &input.scene.weather,
                genius_factor: input.scene.genius_factor as f32,
                red_cards,
            },
        )?;
        if result.effect.changed != 0
            || result.effect.removed_card != 0
            || result.effect.removed_trauma != 0
        {
            return Err("Audit requires unchanged native lineup".into());
        }
        for player in &result.players {
            let expected = input
                .scene
                .players
                .iter()
                .find(|p| p.id == player.id)
                .ok_or("Missing expected scene player")?;
            if serde_json::to_value(expected).unwrap() != serde_json::to_value(player).unwrap() {
                return Err(format!(
                    "Native cohort scene differs for {}: expected={} actual={}",
                    player.id,
                    serde_json::to_string(expected).unwrap(),
                    serde_json::to_string(player).unwrap()
                ));
            }
        }
        for player in &result.contacts {
            let expected = input
                .contact_context
                .players
                .get(&player.id)
                .ok_or("Missing expected contact player")?;
            if serde_json::to_value(expected).unwrap() != serde_json::to_value(player).unwrap() {
                return Err(format!("Native cohort contact differs for {}", player.id));
            }
        }
        teams.push(serde_json::json!({"side":side,"players":result.players.len(),"effect":result.effect,"references":result.references,"next_link_id":own.reload.as_ref().unwrap().next_link_id}));
    }
    println!(
        "{}",
        serde_json::json!({"actual_kernel_executed":true,"unchanged_scene_contact_exact":true,"native_code_executed":false,"teams":teams})
    );
    Ok(())
}
