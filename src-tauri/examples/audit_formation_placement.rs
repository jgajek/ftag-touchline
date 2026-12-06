//! Non-top placement dry run; formation nationality policy is a separate
//! dependency and is disabled here rather than inferred from substitution rules.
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
    let mut teams = vec![];
    for side in 0..2 {
        let roster = input.contact_context.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing native roster")?;
        let eligible = ftag_editor::formation_selection::create_fix_list(roster)?;
        let players: Vec<_> = eligible.iter().map(|id| &roster.players[*id]).collect();
        let params = ftag_editor::formation::ScoreParameters {
            match_id: roster.match_id.clone().ok_or("Missing competition")?,
            ..Default::default()
        };
        let mut matrix: [Vec<f32>; 4] = std::array::from_fn(|_| vec![]);
        let mut flags = vec![];
        for player in &players {
            let result = ftag_editor::formation::evaluate(
                player,
                &params,
                ftag_editor::formation::ScoreOptions {
                    ban: true,
                    repair: true,
                    junior_preset: false,
                },
                None,
                &mut rng,
                &mut raw,
            )?;
            for role in 0..4 {
                matrix[role].push(result.score[role]);
            }
            flags.push(result.flag);
        }
        let current = if roster.profile {
            Some(ftag_editor::formation_selection::current_team_score(
                &players,
                &params,
                &[],
                None,
                &mut rng,
                &mut raw,
            )?)
        } else {
            None
        };
        let ranked = ftag_editor::formation_selection::sort_class_index(&players, &matrix, &[])?;
        let selected = ftag_editor::formation_selection::find_team(
            &ranked.scores,
            &ranked.indices,
            &flags,
            None,
            None,
            current.as_ref(),
        )?;
        let selected_players: Vec<_> = selected.players.iter().map(|i| players[*i]).collect();
        let placement = ftag_editor::formation_placement::generate(
            &selected_players,
            &selected.fill,
            None,
            &mut rng,
            &mut raw,
        )?;
        let placement_roles = eligible
            .iter()
            .map(|id| {
                let p = roster.field_start_position(*id, 0)?;
                let role =
                    ftag_editor::formation_selection::placement_role([p[1] as f32, p[0] as f32])?;
                Ok(serde_json::json!({"manage_id":id,"role":role}))
            })
            .collect::<Result<Vec<_>, String>>()?;
        teams.push(serde_json::json!({"side":side,"eligible":eligible,"placement_roles":placement_roles,"selected":selected,"placement":placement}));
    }
    println!(
        "{}",
        serde_json::json!({"quota_mode":"disabled_for_scoring_audit","start_index":start,"next_index":rng.index,"raw":raw,"teams":teams})
    );
    Ok(())
}
