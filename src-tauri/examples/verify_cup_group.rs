//! Read-only NDJSON adapter for independent saved cup-group oracles.
use ftag_editor::cup_group::Schedule;
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Input {schedule:Schedule,fixture:[u32;2]}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Input>(&line.map_err(|e|e.to_string())?)
            .map_err(|e|e.to_string()).and_then(|v|v.schedule.progress(v.fixture));
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
