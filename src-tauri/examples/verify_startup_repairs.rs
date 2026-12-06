//! Existing-player kickoff repair callback, with incomplete junior branches.
use ftag_editor::{startup_repairs,roster::Capture};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Request {roster:Capture,main_size:usize}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Request>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())
            .and_then(|r|startup_repairs::replay(&r.roster,r.main_size));
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
