//! Pre-kickoff schedule decoder session; no game, save, or match mutation.
use ftag_editor::{planning_fixture::Facts,live_fixture::Raw,roster::Value};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Input {raw:Raw,#[serde(default)] away_perspective:bool,#[serde(default)] weather:Option<Value>}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Input>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string()).and_then(|input| {
            let mut participants=input.raw.setup.clone();if input.away_perspective {participants.swap(0,1);}
            Facts::capture(input.raw,input.weather.as_ref(),&participants)?.summary(&participants)
        });
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
