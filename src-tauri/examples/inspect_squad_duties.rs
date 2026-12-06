//! Source-backed static duties; does not execute match or decision forecasts.
use ftag_editor::{editor::Session,simulation::State,simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,movement,formation_matchup,formation_progression,match_checkpoint};
use serde::{Serialize,Deserialize};use std::{io::{self,Read},path::PathBuf,collections::BTreeMap};
#[derive(Deserialize)]struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,strategies:Vec<(String,Strategy)>}
#[derive(Serialize)]struct Player {manage_id:usize,name:String,position:[i32;2],class:String,ordinary:Option<[[u32;2];8]>,
 skills:Vec<movement::FinishingSkillMatchup>,uncontested_inbound:usize,uncontested_outbound:usize}
#[derive(Serialize)]struct Profile {label:String,players:Vec<Player>,matchup:formation_matchup::Assessment,delivery:formation_progression::DeliveryNetwork,private_digest:String}
#[derive(Serialize)]struct Output {profiles:Vec<Profile>,source_unchanged:bool}
fn inspect(initial:&State,label:String,strategy:&Strategy)->Result<Profile,String> {
 let state=simulation_search::deploy(initial,strategy)?;let private_digest=match_checkpoint::state_digest(&state)?;let side=simulation_search::human_side(&state)?;
 let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing duty identities")?;
 let ids=roster.active.iter().map(|p|(p.field_id,p.manage_id as usize)).collect::<BTreeMap<_,_>>();
 let ordinary=movement::finishing_reserves(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let skills=movement::finishing_skill_matchups(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let matchup=formation_matchup::assess(&state)?;let delivery=formation_progression::analyse_delivery(&state,&matchup.ordinary_shots)?;
 let mut players=vec![];
 for p in state.scene.players.iter().filter(|p|p.team as usize==side) {
  players.push(Player{manage_id:*ids.get(&p.id).ok_or("Missing duty actor")?,name:p.name.clone(),position:[p.x,p.y],class:p.class.clone(),
   ordinary:ordinary.iter().find(|r|r.actor==p.id).map(|r|r.support),skills:skills.iter().filter(|r|r.actor==p.id).cloned().collect(),
   uncontested_inbound:delivery.uncontested_links.iter().filter(|l|l.receiver_manage_id==ids[&p.id]).count(),
   uncontested_outbound:delivery.uncontested_links.iter().filter(|l|l.source_manage_id==ids[&p.id]).count()});
 }
 if private_digest!=match_checkpoint::state_digest(&state)? {return Err("Duty inspection changed deployed private state".into());}
 Ok(Profile{label,players,matchup,delivery,private_digest})
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if i.strategies.len()>4 {return Err("At most four declared duty profiles".into());}
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let profiles=i.strategies.into_iter().map(|(label,strategy)|inspect(&state,label,&strategy)).collect::<Result<Vec<_>,_>>()?;
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Duty inspection changed original source".into());}
 println!("{}",serde_json::to_string(&Output{profiles,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
