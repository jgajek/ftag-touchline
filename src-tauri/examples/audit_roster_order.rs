//! Compare the ported campaign lineup ordering/placement with a live snapshot.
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
    let mut teams = vec![];
    for side in 0..2 {
        let roster = input.contact_context.restarts[side]
            .roster
            .as_ref()
            .ok_or("Missing campaign roster")?;
        let order = roster.gather_order()?;
        let positions = order
            .iter()
            .map(|id| roster.field_start_position(*id, side as u8))
            .collect::<Result<Vec<_>, _>>()?;
        let mut campaign = roster.clone();
        campaign.update_order()?;
        let campaign_order = &campaign
            .team_fields
            .iter()
            .find(|(key, _)| key == "order")
            .ok_or("Missing campaign order")?
            .1;
        let replacements = roster
            .active
            .iter()
            .map(|p| roster.find_replacement(p.manage_id as usize, false, false))
            .collect::<Result<Vec<_>, _>>()?;
        let keepers = roster.evaluate_keeper(false, false)?;
        teams.push(serde_json::json!({"order": order, "positions": positions, "campaign_order": campaign_order, "replacement_dry_run": replacements, "keeper_dry_run": keepers}));
    }
    println!(
        "{}",
        serde_json::to_string(&teams).map_err(|e| e.to_string())?
    );
    Ok(())
}
