//! Forced real callback + two-team phase on unchanged native capture. This
//! audits the modeled frame without invoking native code or executing a play.
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    draw_snapshot: ftag_editor::draw_forecast::Snapshot,
    contact_context: ftag_editor::discipline::Captured,
}
fn equal_models(
    expected: &Input,
    s: &ftag_editor::play_calculator::Scene,
    c: &ftag_editor::discipline::Captured,
) -> Result<(), String> {
    if serde_json::to_value(&expected.scene).unwrap() != serde_json::to_value(s).unwrap() {
        return Err("Full reload changed unchanged scene".into());
    }
    if serde_json::to_value(&expected.contact_context.players).unwrap()
        != serde_json::to_value(&c.players).unwrap()
    {
        return Err("Full reload changed unchanged contact players".into());
    }
    let mut old = serde_json::to_value(&expected.contact_context).unwrap();
    let mut new = serde_json::to_value(c).unwrap();
    for value in [&mut old, &mut new] {
        for restart in value["restarts"].as_array_mut().unwrap() {
            restart.as_object_mut().unwrap().remove("roster");
        }
    }
    if old != new {
        return Err("Full reload changed unchanged context outside campaign-roster saves".into());
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let input: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut s = input.scene.clone();
    let mut c = input.contact_context.clone();
    let mut rng = input.draw_snapshot.generator.clone();
    let start = rng.index;
    let mut raw = vec![];
    let mut forced = vec![];
    for side in 0..2 {
        let done = ftag_editor::field_match_reload::load(
            &mut c,
            &mut s,
            side,
            ftag_editor::field_reload::LoadOptions {
                reset: true,
                ..Default::default()
            },
            &mut rng,
            &mut raw,
        )?;
        if !done.driver.reloaded || done.applied.is_none() {
            return Err("Real runtime callback did not execute".into());
        }
        forced.push(serde_json::json!({"side":side,"effect":done.driver.effect}));
    }
    equal_models(&input, &s, &c)?;
    let forced_index = rng.index;
    let forced_raw = raw.clone();
    let mut s = input.scene.clone();
    let mut c = input.contact_context.clone();
    let mut rng = input.draw_snapshot.generator.clone();
    let mut raw = vec![];
    let done = ftag_editor::field_match_reload::process(
        &mut c,
        &mut s,
        ftag_editor::field_match_reload::ProcessOptions {
            affected_team: 0,
            card: 0,
            injury: false,
        },
        &mut rng,
        &mut raw,
    )?;
    equal_models(&input, &s, &c)?;
    for m in c
        .restarts
        .iter()
        .flat_map(|r| &r.roster.as_ref().unwrap().active)
    {
        let v = &m
            .runtime
            .as_ref()
            .ok_or("Missing reset native runtime")?
            .values;
        let f = |key: &str| match v.as_value() {
            ftag_editor::roster::Value::Object(v) => {
                v.iter().find(|(k, _)| k == key).map(|(_, v)| v)
            }
            _ => None,
        };
        if f("turn_p0") != f("p") {
            return Err("Native turn position did not reset".into());
        }
    }
    println!(
        "{}",
        serde_json::json!({"forced_callbacks":forced,"forced_scene_contact_exact":true,"non_roster_context_exact":true,"start_index":start,"forced_next_index":forced_index,"forced_raw":forced_raw,"process_scene_contact_exact":true,"process_reloads":done.teams.iter().map(|t|t.driver.reloaded).collect::<Vec<_>>(),"process_next_index":rng.index,"process_raw":raw,"turn_positions_reset":true,"native_code_executed":false})
    );
    Ok(())
}
