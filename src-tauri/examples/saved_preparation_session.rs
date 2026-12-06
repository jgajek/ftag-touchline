//! JSON-lines harness for Touchline's read-only save preparation entry.
use std::io::{self,BufRead,Write};
fn main()->Result<(),String> {
    let session=ftag_editor::editor::Session::open(std::env::args().nth(1).ok_or("saved_preparation_session SAVE")?.into())?;
    let mut stdout=io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<serde_json::Value,String>=(||{
            let value:serde_json::Value=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            match value["op"].as_str() {
                Some("catalog")=>serde_json::to_value(ftag_editor::saved_preparation::catalog(&session)?),
                Some("snapshot")=>serde_json::to_value(session.snapshot()?),
                Some("prepare")=>serde_json::to_value(ftag_editor::saved_preparation::prepare(&session,
                    &serde_json::from_value(value["request"].clone()).map_err(|e|e.to_string())?)?),
                Some("advise")=>serde_json::to_value(ftag_editor::saved_preparation::advise(&session,
                    &serde_json::from_value(value["request"].clone()).map_err(|e|e.to_string())?)?),
                _=>return Err("Choose catalog, prepare or advise".into()),
            }.map_err(|e|e.to_string())
        })();
        writeln!(stdout,"{}",serde_json::to_string(&result).unwrap()).map_err(|e|e.to_string())?;
        stdout.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
