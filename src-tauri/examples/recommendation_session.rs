//! JSON-lines harness for consecutive calls through the desktop's exact cache.
use std::io::{self, BufRead, Write};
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
fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let result: Result<_, String> = (|| {
            let line = line.map_err(|e| e.to_string())?;
            let i: Input = serde_json::from_str(&line).map_err(|e| e.to_string())?;
            ftag_editor::recommendation_cache::evaluate_with_ai(
                &i.scene,
                &i.snapshot,
                &i.context,
                i.options,
                i.native_ai_snapshot.as_ref(),
            )
        })();
        writeln!(stdout, "{}", serde_json::to_string(&result).unwrap()).unwrap();
        stdout.flush().unwrap();
    }
}
