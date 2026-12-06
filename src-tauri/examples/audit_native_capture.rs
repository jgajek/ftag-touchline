//! Offline native capture finder audit. Never calls or changes the game.
use ftag_editor::{
    native_ai as ai, native_ai_capture as capture, native_ai_capture_routes as routes,
    native_ai_flight,
    native_ai_map::Map,
    native_ai_skill::LocalContext,
    native_ai_values::{self, Category},
};
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    contact_context: ftag_editor::discipline::Captured,
    native_ai_snapshot: ai::Snapshot,
    draw_snapshot: ftag_editor::draw_forecast::Snapshot,
}
fn main() -> Result<(), String> {
    let mut raw = String::new();
    io::stdin()
        .read_to_string(&mut raw)
        .map_err(|e| e.to_string())?;
    let mut input: Input =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    input.native_ai_snapshot.validate()?;
    let team = input
        .native_ai_snapshot
        .teams
        .iter()
        .position(|t| t.automatic)
        .ok_or("No automatic team")? as u8;
    if input.native_ai_snapshot.teams[team as usize].armed {
        return Err("Armed AI plan must continue instead of selecting a fresh capture".into());
    }
    let opening_pass = std::env::args().any(|a| a == "--after-selected-pass-and-end-turn");
    if opening_pass {
        if input.scene.action != "pass" {
            return Err("The selected captured action is not a ground pass".into());
        }
        let actor = input
            .scene
            .players
            .iter()
            .find(|p| p.id == input.scene.actor)
            .ok_or("Missing selected passer")?;
        let operation = ftag_editor::native_ai_runtime::Operation::Play {
            native_id: "pass".into(),
            origin: [actor.x, actor.y],
            target: input.scene.target,
            via: None,
        };
        let (scene, snapshot, context, _) = ftag_editor::native_ai_adapter::replay(
            &input.scene,
            &input.draw_snapshot,
            &input.contact_context,
            actor.team,
            &operation,
        )?;
        input.scene = scene;
        input.draw_snapshot = snapshot;
        input.contact_context = context;
    }
    let projected = opening_pass || std::env::args().any(|a| a == "--after-end-turn");
    if projected {
        let active = input.contact_context.active_team();
        if active == team {
            return Err("The automatic team is already active".into());
        }
        let (scene, snapshot, context, _) = ftag_editor::native_ai_adapter::replay(
            &input.scene,
            &input.draw_snapshot,
            &input.contact_context,
            active,
            &ftag_editor::native_ai_runtime::Operation::EndTurn,
        )?;
        input.scene = scene;
        input.draw_snapshot = snapshot;
        input.contact_context = context;
    }
    let map = Map::from_match(&input.scene, &input.contact_context, team)?;
    let context = capture::Context::from_match(&map, &input.contact_context)?
        .ok_or("The opposing team does not own the ball")?;
    let local = LocalContext::from_match(
        &map,
        &input.contact_context,
        input.scene.genius_factor as f32,
    )?;
    let flight = native_ai_flight::Context::from_match(&map, &input.contact_context)?;
    let time = ai::time_info(&input.contact_context, team)?;
    let mut generator = input.native_ai_snapshot.generator;
    let found = routes::find(
        &map,
        &context,
        time.point_left,
        time.turn_left,
        &local,
        &flight,
        None,
        &mut generator,
    )?;
    let rated = found
        .ranked
        .iter()
        .map(|p| ai::RatedAction {
            value: p.value,
            has_sequence: !p.steps.is_empty(),
        })
        .collect::<Vec<_>>();
    let selected = native_ai_values::select(
        Category::Capture,
        &rated,
        0.,
        time.turn_left,
        false,
        &mut generator,
    )?;
    let action = selected
        .index
        .map(|i| {
            let plan = &found.ranked[i];
            let items = plan
                .steps
                .iter()
                .map(|s| {
                    s.payload
                        .ok_or("Missing native capture command".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            ftag_editor::native_ai_adapter::portable_action(plan.value, &items)
        })
        .transpose()?;
    println!("{}",serde_json::to_string(&serde_json::json!({"team":team,"projected_end_turn":projected,"points":time.point_left,"candidate_count":rated.len(),"generation_draws":found.raw.len(),"selection":selected,"action":action,"generator_after":generator,
 "whole_reply_verified":false,"scope":"Capture finder only; not complete dispatch or action execution"})).map_err(|e|e.to_string())?);
    Ok(())
}
