//! Offline source-rule harness; cup fixtures remain disabled in the app.
use std::io::{self, BufRead, Write};
use serde::Deserialize;
use ftag_editor::{simulation::State, shootout_match};
#[derive(Deserialize)]
struct Request {state:State, setup_sides:[u8;2], human_club:u8, max_kicks:usize, split:Option<usize>,
    checkpoint:Option<shootout_match::Checkpoint>,#[serde(default)] export_checkpoint:bool}
fn main() {
    let mut out = io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<serde_json::Value,String> = (|| {
            let r:Request = serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            if r.export_checkpoint || r.checkpoint.is_some() || r.split.is_some() {
                let mut runner=if let Some(checkpoint)=r.checkpoint {
                    shootout_match::Runner::resume(&r.state,&checkpoint)?
                }else{shootout_match::Runner::start(&r.state,r.setup_sides,r.human_club)?};
                let split=r.split.unwrap_or(r.max_kicks);
                for _ in 0..split.min(r.max_kicks) {
                    if runner.complete() {break;} runner.advance()?;
                }
                // Round-trip both pieces through portable JSON before resume.
                let state=serde_json::from_value(serde_json::to_value(runner.state()).unwrap()).map_err(|e|e.to_string())?;
                let checkpoint=serde_json::from_value(serde_json::to_value(runner.checkpoint()).unwrap()).map_err(|e|e.to_string())?;
                runner=shootout_match::Runner::resume(&state,&checkpoint)?;
                for _ in split.min(r.max_kicks)..r.max_kicks {
                    if runner.complete() {break;} runner.advance()?;
                }
                if r.export_checkpoint {
                    let checkpoint=runner.checkpoint();
                    Ok(serde_json::json!({"report":runner.into_report(),"checkpoint":checkpoint}))
                }else{serde_json::to_value(runner.into_report())}
            } else {
                serde_json::to_value(shootout_match::run(&r.state,r.setup_sides,r.human_club,r.max_kicks)?)
            }.map_err(|e|e.to_string())
        })();
        writeln!(out,"{}",serde_json::to_string(&result).unwrap()).unwrap();out.flush().unwrap();
    }
}
