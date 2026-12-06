//! Read-only cup setup/manager research harness. Full cup runs are still gated.
use std::{io::{self,BufRead,Write},path::PathBuf};
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,simulation::State};
fn main() {
    let mut out=io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<serde_json::Value,String>=(||{
            let v:serde_json::Value=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            if v["op"]=="half" {
                let s:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
                let mut manager=s.manager_motivation.ok_or("Missing manager")?;
                let mut rosters=s.contact_context.restarts.into_iter().map(|r|r.roster.ok_or("Missing roster")).collect::<Result<Vec<_>,_>>()?;
                let score=serde_json::from_value(v["score"].clone()).map_err(|e|e.to_string())?;
                let mut generator=s.contact_context.campaign_generator;
                manager.prepare(&mut rosters,s.sides,2,None,score,&mut generator)?;
                Ok(serde_json::json!({"manager":manager,"generator":generator,"rosters":rosters}))
            }else if v["op"]=="completion" {
                let f:ftag_editor::cup_fixture::Fixture=serde_json::from_value(v["fixture"].clone()).map_err(|e|e.to_string())?;
                let score=serde_json::from_value(v["score"].clone()).map_err(|e|e.to_string())?;
                Ok(serde_json::json!({"qualified":f.qualified(score)?,"penalties":f.need_penalties(score)?}))
            }else{
                let session=Session::open(PathBuf::from(v["save"].as_str().ok_or("Missing source save")?))?;
                let teams=serde_json::from_value(v["teams"].clone()).map_err(|e|e.to_string())?;
                let seeds=serde_json::from_value(v["seeds"].clone()).map_err(|e|e.to_string())?;
                let context:MatchContext=serde_json::from_value(v["context"].clone()).map_err(|e|e.to_string())?;
                let state=save::prepare_managed_opponent_seeded_match(&session,teams,seeds,save::Preparation::Saved,&context,None)?;
                Ok(serde_json::json!({"state":state}))
            }
        })();
        writeln!(out,"{}",serde_json::to_string(&result).unwrap()).unwrap();out.flush().unwrap();
    }
}
