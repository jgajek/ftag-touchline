//! Read-only dry run of actual load_changes and cohort/context callback.
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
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
    let mut rows = vec![];
    let mut runtime_reload_executed = false;
    for side in 0..2 {
        let loaded = ftag_editor::field_match_reload::load(
            &mut input.contact_context,
            &mut input.scene,
            side,
            ftag_editor::field_reload::LoadOptions::default(),
            &mut rng,
            &mut raw,
        )?;
        runtime_reload_executed |= loaded.applied.is_some();
        let result = loaded.driver;
        let roster = input.contact_context.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing native roster")?;
        let order = roster.gather_order()?;
        let first_kicker = ftag_editor::field_reload::first_kicker(&roster.players, &order)?;
        let roles=roster.active.iter().filter_map(|p|p.start_position.map(|start|(p.field_id,start))).map(|(field_id,start)|Ok(serde_json::json!({"field_id":field_id,"role":ftag_editor::field_reload::role(side,start)?}))).collect::<Result<Vec<_>,String>>()?;
        rows.push(serde_json::json!({"side":side,"automatic":result.automatic,"backup_added":result.backup_added,"reload_required":result.reloaded,"load":result,"campaign_order":order,"first_kicker_slot":first_kicker,"start_roles":roles}));
    }
    println!(
        "{}",
        serde_json::json!({"phase":"load_changes_with_cohort_callback","runtime_reload_executed":runtime_reload_executed,"start_index":start,"next_index":rng.index,"raw":raw,"teams":rows})
    );
    Ok(())
}
