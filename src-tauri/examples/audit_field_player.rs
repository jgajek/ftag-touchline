//! Compare the base initializer with independently captured native objects.
//! This does not execute native load_replace or claim full reload coverage.
use ftag_editor::{
    field_player::{load_parameters, Parameters},
    roster::Value,
};
use serde::Deserialize;
use std::io::{self, Read};
#[derive(Deserialize)]
struct Input {
    genius_factor: f32,
    license_game: bool,
    players: Vec<Row>,
    weather: String,
}
#[derive(Deserialize)]
struct Row {
    team: u8,
    manage_id: usize,
    campaign: Value,
    runtime: Value,
    nation: Option<Value>,
    stat: Option<Value>,
    create_member_order: Vec<String>,
    patches: Vec<ftag_editor::match_attributes::Patch>,
    red_cards: u32,
    expected_scene: ftag_editor::play_calculator::Footballer,
    expected_contact: ftag_editor::discipline::Player,
}
fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value, String> {
    match value {
        Value::Object(v) | Value::Table(v) => v
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .ok_or_else(|| format!("Missing {key}")),
        _ => Err("Expected native object".into()),
    }
}
fn exact(a: &Value, b: &Value, path: &str) -> Result<(), String> {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) if (*a as f32).to_bits() == (*b as f32).to_bits() => {
            Ok(())
        }
        (Value::Object(a), Value::Object(b)) | (Value::Table(a), Value::Table(b))
            if a.len() == b.len() =>
        {
            for ((ka, a), (kb, b)) in a.iter().zip(b) {
                if ka != kb {
                    return Err(format!("{path}: key {ka:?} != {kb:?}"));
                }
                exact(a, b, &format!("{path}.{ka}"))?;
            }
            Ok(())
        }
        _ if a == b => Ok(()),
        _ => Err(format!("{path}: {a:?} != {b:?}")),
    }
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let input: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    if input.players.is_empty() {
        return Err("No native player evidence".into());
    }
    let mut rows = vec![];
    for row in input.players {
        let created = ftag_editor::field_player::create(0, row.team)?;
        let Value::Object(created) = created else {
            unreachable!()
        };
        let keys: Vec<_> = created.iter().map(|(k, _)| k).collect();
        if row
            .create_member_order
            .iter()
            .take(keys.len())
            .collect::<Vec<_>>()
            != keys
        {
            return Err(format!(
                "Native create_man member order differs for team{} player{}",
                row.team, row.manage_id
            ));
        }
        // Poison the base so an identity/no-op implementation cannot pass.
        let mut calculated = row.runtime.clone();
        if let Value::Object(v) = &mut calculated {
            let old = v
                .iter_mut()
                .find(|(k, _)| k == "base")
                .ok_or("Missing base")?;
            old.1 = Value::Null;
        } else {
            return Err("Expected mutable native runtime object".into());
        }
        load_parameters(
            &mut calculated,
            &row.campaign,
            row.stat.as_ref(),
            Parameters {
                genius_factor: input.genius_factor,
                nation_definition: row.nation.as_ref(),
                license_game: input.license_game,
            },
        )?;
        for key in [
            "base",
            "potential",
            "genius_f",
            "class",
            "class_star",
            "tree",
            "energy",
            "card",
            "trauma",
            "fake_param",
            "nation_skill",
            "maxed_exp",
        ] {
            exact(
                field(&calculated, key)?,
                field(&row.runtime, key)?,
                &format!("team{} player{}.{key}", row.team, row.manage_id),
            )?;
        }
        ftag_editor::field_player::rebuild_abilities(&mut calculated)?;
        for key in ["skill", "talent", "skill_info"] {
            exact(
                field(&calculated, key)?,
                field(&row.runtime, key)?,
                &format!("team{} player{}.{key}", row.team, row.manage_id),
            )?;
        }
        ftag_editor::field_player::update_physics(
            &mut calculated,
            &input.weather,
            input.genius_factor,
            row.red_cards,
            &row.patches,
        )?;
        let (projected, contact) = ftag_editor::field_projection::project(
            &calculated,
            ftag_editor::field_projection::Context {
                weather: &input.weather,
                genius_factor: input.genius_factor,
                red_cards: row.red_cards,
                anger_rate: row
                    .expected_contact
                    .sporting_anger
                    .as_ref()
                    .ok_or("Missing native anger rate")?
                    .rate,
                recovery_days: row.expected_contact.recovery_days,
                wall: row.expected_contact.wall,
                is_presser: row.expected_contact.is_presser,
            },
            &row.patches,
        )?;
        let expected_scene =
            serde_json::to_value(&row.expected_scene).map_err(|e| e.to_string())?;
        let actual_scene = serde_json::to_value(&projected).map_err(|e| e.to_string())?;
        if expected_scene != actual_scene {
            return Err(format!("Projected scene differs for team{} player{}: expected={expected_scene} actual={actual_scene}",row.team,row.manage_id));
        }
        let expected_contact =
            serde_json::to_value(&row.expected_contact).map_err(|e| e.to_string())?;
        let actual_contact = serde_json::to_value(&contact).map_err(|e| e.to_string())?;
        if expected_contact != actual_contact {
            return Err(format!("Projected contact differs for team{} player{}: expected={expected_contact} actual={actual_contact}",row.team,row.manage_id));
        }
        for key in [
            "param",
            "param_energy",
            "class_exp",
            "action_skill",
            "action_skill_init",
            "action_energy",
            "action_viol",
            "luck_bonus",
            "weak_skill",
            "skill",
            "skill2",
            "talent",
        ] {
            exact(
                field(&calculated, key)?,
                field(&row.runtime, key)?,
                &format!("team{} player{}.{key}", row.team, row.manage_id),
            )?;
        }
        rows.push(serde_json::json!({"team":row.team,"manage_id":row.manage_id,"exact":true}));
    }
    println!(
        "{}",
        serde_json::json!({"players":rows,"base_initializer_exact":true,"create_member_order_exact":true,"ability_rebuild_exact":true,"physics_rebuild_exact":true,"scene_contact_projection_exact":true,"native_reload_executed":false})
    );
    Ok(())
}
