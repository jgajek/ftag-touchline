//! Reports native float bits and skill potentials for an independent raw-memory audit.
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
}
fn main() -> Result<(), String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let i: Input =
        serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let rows:Vec<_>=i.scene.players.iter().map(|p| {
        let values=ftag_editor::play_calculator::effective_attributes(p,&i.scene.weather);
        serde_json::json!({"id":p.id,"attribute_bits":values.map(|v|((v/100.) as f32).to_bits()),
            "initial_skill":ftag_editor::crossing::skill_potential(&i.scene,p),
            "passive_skill":ftag_editor::crossing::skill_potential_for(&i.scene,p,false)})
    }).collect();
    println!(
        "{}",
        serde_json::to_string(&rows).map_err(|e| e.to_string())?
    );
    Ok(())
}
