//! Read-only source-rule harness; does not enable a match format.
use std::io::{self,BufRead,Write};
fn main() {
    let mut stdout=io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<serde_json::Value,String>=(||{
            let v:serde_json::Value=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            if v["op"]=="winner" {
                let item=serde_json::from_value(v["item"].clone()).map_err(|e|e.to_string())?;
                serde_json::to_value(ftag_editor::cup_completion::winner(&item,v["away_goals"].as_bool().unwrap_or(false))?)
            }else{
                let facts=serde_json::from_value(v["facts"].clone()).map_err(|e|e.to_string())?;
                serde_json::to_value(ftag_editor::cup_completion::need_penalties(&facts)?)
            }.map_err(|e|e.to_string())
        })();
        writeln!(stdout,"{}",serde_json::to_string(&result).unwrap()).unwrap();stdout.flush().unwrap();
    }
}
