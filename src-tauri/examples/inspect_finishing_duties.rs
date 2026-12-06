//! Source-backed static finishing profiles; no match roll or action is executed.
use ftag_editor::{editor::Session,simulation::State,simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,formation_attack,formation_finishing,match_checkpoint};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,#[serde(default)] alternatives:Vec<Strategy>}
#[derive(Serialize)]
struct Deployment {label:String,profile:formation_finishing::Profile,removed_finishers:Vec<usize>,private_digest:String}
#[derive(Serialize)]
struct Output {baseline:formation_finishing::Profile,review:formation_attack::Report,proposals:Vec<Deployment>,alternatives:Vec<Deployment>,source_unchanged:bool,elapsed_ms:f64}
fn inspect(initial:&State,before:&State,profile:&formation_finishing::Profile,strategy:&Strategy)->Result<Deployment,String> {
 let side=simulation_search::human_side(before)?;let after=simulation_search::deploy(initial,strategy)?;
 let streams=|s:&State|serde_json::to_vec(&(&s.draw_snapshot,&s.native_ai_snapshot,&s.contact_context.restarts[1-side].roster)).map_err(|e|e.to_string());
 if streams(before)?!=streams(&after)? {return Err("Finishing inspection changed opponent or match RNG".into());}
 let lineup=simulation_search::current_lineup(&after)?;
 let removed_finishers=profile.players.iter().filter(|p|!lineup.iter().any(|m|m.manage_id==p.manage_id)).map(|p|p.manage_id).collect();
 let private_digest=match_checkpoint::state_digest(&after)?;let next=formation_finishing::analyse(&after)?;
 if private_digest!=match_checkpoint::state_digest(&after)? {return Err("Finishing analysis mutated deployed private state".into());}
 Ok(Deployment{label:strategy.label.clone(),profile:next,removed_finishers,private_digest})
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if i.alternatives.len()>2 {return Err("At most two predeclared alternative profiles".into());}
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let before=simulation_search::deploy(&state,&i.strategy)?;let original=match_checkpoint::state_digest(&before)?;let start=std::time::Instant::now();
 let baseline=formation_finishing::analyse(&before)?;let review=formation_attack::propose(&state,&i.strategy,1)?;
 let proposals=review.proposals.iter().map(|p|inspect(&state,&before,&baseline,&p.strategy)).collect::<Result<Vec<_>,_>>()?;
 let alternatives=i.alternatives.iter().map(|p|inspect(&state,&before,&baseline,p)).collect::<Result<Vec<_>,_>>()?;
 let elapsed_ms=start.elapsed().as_secs_f64()*1000.;
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && original==match_checkpoint::state_digest(&before)?
  && session.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Finishing inspection changed its source save or private kickoff".into());}
 println!("{}",serde_json::to_string(&Output{baseline,review,proposals,alternatives,source_unchanged,elapsed_ms}).map_err(|e|e.to_string())?);Ok(())
}
