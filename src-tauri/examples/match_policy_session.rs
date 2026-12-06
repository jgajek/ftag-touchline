//! JSON-lines harness for Touchline's exact match-policy advice/cache.
use std::io::{self,BufRead,Write};
#[derive(serde::Deserialize)]
struct Input {
    scene:ftag_editor::play_calculator::Scene,snapshot:ftag_editor::draw_forecast::Snapshot,
    context:ftag_editor::discipline::Captured,plan:ftag_editor::match_policy::Policy,clubs:ftag_editor::match_policy::Clubs,
    #[serde(alias="nativeAiSnapshot")] native_ai_snapshot:ftag_editor::native_ai::Snapshot,
    #[serde(default="enabled",alias="allowEndTurn")] allow_end_turn:bool,
}
fn enabled()->bool {true}
fn main() {
    let mut out=io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<_,String>=(||{
            let i:Input=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            ftag_editor::match_policy::evaluate(&i.scene,&i.snapshot,&i.context,&i.plan,&i.clubs,&i.native_ai_snapshot,i.allow_end_turn)
        })();
        writeln!(out,"{}",serde_json::to_string(&result).unwrap()).unwrap();out.flush().unwrap();
    }
}
