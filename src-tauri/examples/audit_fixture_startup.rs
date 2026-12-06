//! Read-only startup coverage over every save club, role and orientation.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::{MatchContext,Competition},cup_fixture::Fixture};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read,Write},path::PathBuf,time::Instant};
#[derive(Deserialize)]
struct Input {path:PathBuf,rows:PathBuf,limit:Option<usize>}
#[derive(Serialize)]
struct Row {index:usize,club:u32,name:String,country:String,role:&'static str,human_home:bool,teams:[u32;2],seeds:save::OpponentPreparationSeeds,
 prepared:bool,validated:bool,error:Option<String>,active_human:Option<usize>,active_ai:Option<usize>,global_index:Option<u32>,prepare_ms:f64}
fn validate(state:&ftag_editor::simulation::State,human_home:bool,seeds:save::OpponentPreparationSeeds)->Result<(),String> {
 ftag_editor::preparation_advice::validate(state)?;
 let side=usize::from(!human_home);let ai=state.native_ai_snapshot.as_ref().ok_or("Missing native AI")?;
 if state.sides[side]!=0 || !state.draw_snapshot.human[side] || state.draw_snapshot.human[1-side]
  || ai.teams[side].automatic || !ai.teams[1-side].automatic {return Err("Wrong native physical controller assignment".into());}
 let (action,_,private)=save::KickoffSeeds{action_seed:seeds.action_seed,campaign_seed:seeds.global_seed}.initialize()?;
 if state.draw_snapshot.generator!=action.generator || ai.generator!=private.generator {return Err("Startup unexpectedly consumed action/private AI RNG".into());}
 if !state.scene.players.iter().any(|p|p.id==state.scene.actor) || !state.scene.players.iter().any(|p|p.id==state.scene.ball) {return Err("Kickoff actor/ball is absent from the pitch".into());}
 Ok(())
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let session=Session::open(v.path.clone())?;let original=session.save.bytes.clone();let file=std::fs::read(&v.path).map_err(|e|e.to_string())?;
 let probe=Instant::now();let catalog=save::clubs(&session)?;let catalog_probe_ms=probe.elapsed().as_secs_f64()*1000.;
 let total=catalog.len()*4;let target=v.limit.unwrap_or(total).min(total);
 let mut output=std::fs::OpenOptions::new().write(true).create_new(true).open(&v.rows).map_err(|e|e.to_string())?;
 let context=MatchContext{competition:Competition::MainCup,cup:Some(Fixture{round:"final".into(),part:0,part_count:1,away_goals:false,first_leg_score:None,group:None}),..Default::default()};
 let started=Instant::now();let mut failures=0;let mut prepared=0;let mut elapsed=0.;let mut active_hist=std::collections::BTreeMap::<usize,usize>::new();
 for index in 0..target {
  let club=&catalog[index/4];let role=index%4/2;let human_home=index%2==0;let peer=if club.id==5203 {6204}else{5203};
  let teams=if role==0 {[club.id,peer]}else{[peer,club.id]};
  let seeds=save::OpponentPreparationSeeds{action_seed:13_000_001+index as u32*101,global_seed:15_000_007+index as u32*211,tour:23};
  let mut row=Row{index,club:club.id,name:club.name.clone(),country:club.country.clone(),role:if role==0 {"human"}else{"native_ai"},human_home,teams,seeds,
   prepared:false,validated:false,error:None,active_human:None,active_ai:None,global_index:None,prepare_ms:0.};
  let now=Instant::now();let result=save::prepare_managed_opponent_oriented_seeded_match(&session,teams,seeds,save::Preparation::Saved,&context,None,human_home);
  row.prepare_ms=now.elapsed().as_secs_f64()*1000.;elapsed+=row.prepare_ms;
  match result {
   Err(error)=>{row.error=Some(error);failures+=1;},
   Ok(state)=>{
    prepared+=1;row.prepared=true;let side=usize::from(!human_home);
    row.active_human=state.contact_context.restarts[side].roster.as_ref().map(|r|r.active.len());row.active_ai=state.contact_context.restarts[1-side].roster.as_ref().map(|r|r.active.len());
    row.global_index=Some(state.contact_context.campaign_generator.index);
    if let Some(n)=row.active_human {*active_hist.entry(n).or_default()+=1;}
    match validate(&state,human_home,seeds) {Ok(())=>row.validated=true,Err(error)=>{row.error=Some(error);failures+=1;}}
   }
  }
  serde_json::to_writer(&mut output,&row).map_err(|e|e.to_string())?;writeln!(output).map_err(|e|e.to_string())?;
  if (index+1)%32==0 || index+1==target {output.flush().map_err(|e|e.to_string())?;eprintln!("{}",serde_json::json!({"processed":index+1,"target":target,"failures":failures,"mean_prepare_ms":elapsed/(index+1) as f64,"wall_seconds":started.elapsed().as_secs_f64()}));}
 }
 let source_unchanged=session.save.bytes==original && std::fs::read(&v.path).map_err(|e|e.to_string())?==file;
 if !source_unchanged {return Err("Startup audit mutated source save/session".into());}
 println!("{}",serde_json::json!({"clubs":catalog.len(),"available_cases":total,"processed":target,"prepared":prepared,"failures":failures,"validated":target-failures,
  "catalog_probe_ms":catalog_probe_ms,"mean_prepare_ms":elapsed/target.max(1) as f64,"active_human_histogram":active_hist,"wall_seconds":started.elapsed().as_secs_f64(),"source_unchanged":source_unchanged,"rows":v.rows,"full_matches_executed":0}));
 Ok(())
}
