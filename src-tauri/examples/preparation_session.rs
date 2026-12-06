//! JSON-lines harness for the same preparation command used by Touchline.
use std::io::{self,BufRead,Write};
fn main() {
    let mut stdout=io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<_,String>=(||{
            let value:serde_json::Value=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            let state=serde_json::from_value(value.get("state").cloned().unwrap_or_else(||value.clone())).map_err(|e|e.to_string())?;
            let priority=value.get("priority").map(|v|serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?
                .unwrap_or(ftag_editor::turn_search::Priority::Balanced);
            if value.get("formation_candidate").and_then(|v|v.as_bool()).unwrap_or(false) {
                if value.get("candidate_hints").is_some() || value.get("health_placement").and_then(|v|v.as_bool()).unwrap_or(false) {return Err("Choose formation review, candidate hints or health placement".into());}
                ftag_editor::preparation_advice::advise_with_formation_candidate(&state,priority,value.get("health_candidate").and_then(|v|v.as_bool()).unwrap_or(false))
            }else if let Some(hints)=value.get("candidate_hints") {
                if value.get("health_placement").and_then(|v|v.as_bool()).unwrap_or(false) {return Err("Choose candidate hints or health placement, not both".into());}
                let hints:Vec<ftag_editor::preparation_portfolio::Hint>=serde_json::from_value(hints.clone()).map_err(|e|e.to_string())?;
                let allocation=value.get("portfolio_allocation").map(|v|serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();
                ftag_editor::preparation_advice::advise_with_portfolio_allocation(&state,priority,&hints,allocation)
            }else if value.get("health_placement").and_then(|v|v.as_bool()).unwrap_or(false) {
                ftag_editor::preparation_advice::advise_with_health_placement(&state,priority)
            }else if value.get("health_candidate").and_then(|v|v.as_bool()).unwrap_or(false) {
                ftag_editor::preparation_advice::advise_with_health_candidate(&state,priority)
            }else{ftag_editor::preparation_advice::advise(&state,priority)}
        })();
        writeln!(stdout,"{}",serde_json::to_string(&result).unwrap()).unwrap();stdout.flush().unwrap();
    }
}
