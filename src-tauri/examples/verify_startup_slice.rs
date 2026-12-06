//! Portable native checkSlice transition verifier (does not invoke game code).
use ftag_editor::startup_slice::{self,Input};
use std::io::{self,BufRead,Write};
fn main()->Result<(),String> {
    let mut out=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let input:Input=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let result=startup_slice::replay(&input);
        writeln!(out,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    }
    out.flush().map_err(|e|e.to_string())
}
