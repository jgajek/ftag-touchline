//! Read-only action profiles for previously completed simulation reports.
use ftag_editor::opponent_observation::{Actions,Action};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {reports:Vec<Report>}
#[derive(Deserialize)]
struct Report {complete:bool,#[serde(default)] failure:Option<serde_json::Value>,events:Vec<Event>}
#[derive(Deserialize)]
struct Event {team:u8,period:u8,minute:f32,step:Step}
#[derive(Deserialize)]
struct Step {action:String}
#[derive(Serialize)]
struct Output {profiles:Vec<Option<Actions>>,additional_games:usize}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    if input.reports.len()>256 {return Err("Observation corpus exceeds 256 reports".into());}
    let profiles=input.reports.iter().map(|r|Actions::collect(r.complete,r.failure.is_some(),1,
        r.events.iter().map(|e|Action{team:e.team,period:e.period,minute:e.minute,action:&e.step.action}))).collect();
    println!("{}",serde_json::to_string(&Output{profiles,additional_games:0}).map_err(|e|e.to_string())?);
    Ok(())
}
