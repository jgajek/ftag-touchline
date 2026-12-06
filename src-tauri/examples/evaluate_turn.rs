use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input {
    scene: ftag_editor::play_calculator::Scene,
    snapshot: ftag_editor::draw_forecast::Snapshot,
    context: ftag_editor::discipline::Captured,
    #[serde(default)]
    options: ftag_editor::turn_search::Options,
    #[serde(default, alias = "nativeAiSnapshot")]
    native_ai_snapshot: Option<ftag_editor::native_ai::Snapshot>,
}
fn main() -> Result<(), String> {
    let mut s = String::new();
    io::stdin()
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    let i: Input = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&ftag_editor::recommendation_cache::evaluate_with_ai(
            &i.scene,
            &i.snapshot,
            &i.context,
            i.options,
            i.native_ai_snapshot.as_ref()
        )?)
        .unwrap()
    );
    Ok(())
}
