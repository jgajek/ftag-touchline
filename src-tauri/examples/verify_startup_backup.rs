//! Ordered serialized snapshots of ordinary native tactic backup.
use ftag_editor::{startup_backup,roster::Capture};
use std::io::{self,BufRead,Write};
fn main()->Result<(),String> {
    let mut out=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let roster:Capture=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let result=startup_backup::replay(&roster);
        writeln!(out,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    }
    out.flush().map_err(|e|e.to_string())
}
