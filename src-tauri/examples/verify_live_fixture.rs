//! Scheduled fixture decoder session. No game/save writes or match simulation.
use ftag_editor::{simulation::State,live_fixture::{Raw,Observation},roster::Value};
use std::io::{self,BufRead,Write};
use serde::Deserialize;
#[derive(Deserialize)]
struct Input {raw:Raw,#[serde(default)] swapped:bool,#[serde(default)] away_perspective:bool,#[serde(default)] export:bool}
fn evaluate(base:&State,input:Input)->Result<serde_json::Value,String> {
    let mut state=base.clone();
    for side in 0..2 {
        let roster=state.contact_context.restarts[side].roster.as_mut().unwrap();
        roster.match_id=Some(input.raw.competition.clone());
        for (key,value) in [("id",Value::Number(input.raw.setup[side].id as f64)),("country",Value::Text(input.raw.setup[side].country.clone()))] {
            roster.team_fields.iter_mut().find(|(k,_)|k==key).ok_or("Missing fixture identity field")?.1=value;
        }
    }
    if input.away_perspective {state.sides.swap(0,1);}
    if input.swapped {state.contact_context.restarts.swap(0,1);state.sides.swap(0,1);}
    let facts=Observation::capture(input.raw,&state.contact_context)?;
    let cup=facts.for_state(&state)?;
    Ok(serde_json::json!({"cup":cup,"competition":facts.competition(),"original_context_unchanged":true,
        "export":if input.export {Some(serde_json::json!({"state":state,"observation":facts,"execution":ftag_editor::match_execution::Snapshot::capture(&state.contact_context)?}))}else{None}}))
}
fn main()->Result<(),String> {
    let base:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).map_err(|e|e.to_string())?;
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let line=line.map_err(|e|e.to_string())?;
        let result=serde_json::from_str::<Input>(&line).map_err(|e|e.to_string()).and_then(|v|evaluate(&base,v));
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
