//! Conditional music selection at an explicit captured generator, never timing.
use ftag_editor::{startup_rng::{self,MusicEntry},draw_forecast::Generator};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Request {generator:Generator,history:Vec<MusicEntry>,draw_budget:usize}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Request>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())
            .and_then(|r|startup_rng::automatic_music_choice(&r.generator,&r.history,r.draw_budget));
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
