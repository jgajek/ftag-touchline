//! Pure opponent-analysis dry run on a captured campaign roster. No native calls.
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    contact_context: ftag_editor::discipline::Captured,
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let input: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let rosters = input
        .contact_context
        .restarts
        .iter()
        .map(|r| r.roster.as_ref().ok_or("Missing roster"))
        .collect::<Result<Vec<_>, _>>()?;
    let mut teams = vec![];
    for side in 0..2 {
        let own = rosters[side];
        let opponent = rosters[1 - side];
        let threat = ftag_editor::formation_analysis::skill_threat(&opponent.players)?;
        let attacks = ftag_editor::formation_analysis::attack_type(&opponent.players)?;
        let fixed_ids = ftag_editor::formation_selection::create_fix_list(own)?;
        let fixed: Vec<_> = fixed_ids
            .iter()
            .map(|id| own.players[*id].clone())
            .collect();
        let partial = ftag_editor::formation_threat::partial(
            &fixed,
            &opponent.players,
            &[],
            own.match_id.as_deref().ok_or("Missing competition")?,
        )?;
        let selected = ftag_editor::formation_threat::select(
            &fixed,
            &opponent.players,
            own.match_id.as_deref().ok_or("Missing competition")?,
        )?;
        let parameters = ftag_editor::formation_parameters::top(own, &fixed_ids, Some(opponent))?;
        let keepers=ftag_editor::formation_selection::create_fix_list(own)?.iter().map(|id|Ok(serde_json::json!({"manage_id":id,"keeper_threat":ftag_editor::formation_analysis::goalkeeper_threat(&own.players[*id],&threat)?}))).collect::<Result<Vec<_>,String>>()?;
        teams.push(serde_json::json!({"side":side,"opponent_skills":threat,"opponent_attacks":attacks,"keeper_candidates":keepers,"partial_candidates":fixed_ids,"partial":partial,"selected_threats":selected,"parameters":parameters}));
    }
    println!(
        "{}",
        serde_json::json!({"native_analysis_not_executed":true,"rng_consumed":0,"teams":teams})
    );
    Ok(())
}
