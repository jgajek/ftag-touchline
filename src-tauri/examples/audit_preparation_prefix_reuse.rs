//! Read-only cold preparation and independent whole-report prefix fidelity.
use ftag_editor::{editor::Session,simulation::{self,Rules},simulation_save as save,
    simulation_context::MatchContext,preparation_advice,simulation_search,
    match_checkpoint,turn_search::{Options,Priority},simulation_prefix};
use serde::Deserialize;
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,expected_initial:String}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;
    let source=Session::open(i.source.path.clone())?;
    let initial=save::prepare_managed_opponent_oriented_seeded_match(&source,i.source.teams,i.source.seeds,
        save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
    let initial=preparation_advice::human_perspective(&initial)?;
    let frozen=match_checkpoint::state_digest(&initial)?;
    if frozen!=i.expected_initial {return Err("Initial private source binding changed".into());}
    let advice=preparation_advice::advise_with_health_candidate(&initial,Priority::Balanced)?;
    let workflow=simulation_prefix::statistics();
    let trial=advice.chase.as_ref().and_then(|r|r.trials.iter().find(|t|t.attempted && t.complete && t.utility.is_some()))
        .ok_or("No actual complete chase target")?;
    let target=&trial.strategy;let mut parent=target.clone();parent.policy.conditional_search=None;
    let deployed=simulation_search::deploy(&initial,target)?;
    let parent_deployed=simulation_search::deploy(&initial,&parent)?;
    if match_checkpoint::state_digest(&deployed)?!=match_checkpoint::state_digest(&parent_deployed)? {
        return Err("Policy-only parent changed native deployment".into());
    }
    let seed=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,priority:Priority::Balanced,..Default::default()};
    let mut a=Rules{policies:[seed.clone(),seed],..Default::default()};parent.configure_rules(&mut a);
    let mut b=a.clone();target.configure_rules(&mut b);
    let pair=simulation_prefix::audit_pair(&deployed,&a,&b)?;
    if frozen!=match_checkpoint::state_digest(&initial)? || bytes!=source.save.bytes
        || bytes!=std::fs::read(&i.source.path).map_err(|e|e.to_string())? {return Err("Source changed".into());}
    println!("{}",serde_json::json!({"advice":advice,"workflow":workflow,"pair":pair,"source_unchanged":true}));
    Ok(())
}
