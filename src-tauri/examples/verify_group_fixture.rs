//! Scheduled-group facts through the production planning and manager decoders.
use ftag_editor::{planning_fixture::Facts,live_fixture::Raw,roster::Value,manager_motivation};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Input {raw:Raw,#[serde(default)] away_perspective:bool}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Input>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string()).and_then(|v| {
            let mut participants=v.raw.setup.clone();if v.away_perspective {participants.swap(0,1);}
            let summary=Facts::capture(v.raw,Some(&Value::Text("rain".into())),&participants)?.summary(&participants)?;
            let fixture=summary.cup.as_ref().ok_or("Missing group cup")?;
            let mut facts=fixture.manager_facts_for(manager_motivation::CupFamily::Continental,usize::from(summary.human_home))?;
            let before=manager_motivation::cup_chances(&facts)?;facts.lost_first_half=true;
            let losing_half=manager_motivation::cup_chances(&facts)?;
            Ok::<_,String>(serde_json::json!({"summary":summary,"before":before,"losing_half":losing_half}))
        });
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
