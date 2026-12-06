//! Parameterized force recovery and composed existing-player kickoff callbacks.
use ftag_editor::{startup_repairs,roster::Capture};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Request {roster:Capture,#[serde(default)] position:Option<f32>,#[serde(default)] compose:bool}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Request>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string()).and_then(|mut r| {
            if r.compose {serde_json::to_value(startup_repairs::prepare_existing(&r.roster,11)?).map_err(|e|e.to_string())}
            else {
                if let Some(pos)=r.position {r.roster.recover_placement_at(pos)?;}else{r.roster.recover_placement()?;}
                serde_json::to_value(r.roster).map_err(|e|e.to_string())
            }
        });
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
