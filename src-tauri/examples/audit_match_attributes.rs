//! Compare the reconstructed pre-patch pipeline with a read-only native capture.
//! Differences are expected for players with active patches (including keepers).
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
    let i: Input =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut rows = vec![];
    for p in &i.scene.players {
        let c = &i.contact_context.players[&p.id];
        let model = c
            .attribute_model
            .as_ref()
            .ok_or("No native attribute model")?;
        let reconstructed = model.before_patches(p.energy, &i.scene.weather);
        let patched = model.with_patches(
            p.energy,
            &i.scene.weather,
            c.native_patches.as_deref().unwrap_or(&[]),
        );
        let observed = ftag_editor::play_calculator::effective_attributes(p, &i.scene.weather);
        rows.push(serde_json::json!({"id":p.id,"name":p.name,"model":model,
            "energy":p.energy,"weather":i.scene.weather,"observed":observed,
            "before_patches":reconstructed,"delta":std::array::from_fn::<_,4,_>(|a| observed[a]-reconstructed[a]),
            "patches":c.native_patches,"with_patches":patched,"patch_delta":std::array::from_fn::<_,4,_>(|a| observed[a]-patched[a])}));
    }
    println!("{}", serde_json::to_string_pretty(&rows).unwrap());
    Ok(())
}
