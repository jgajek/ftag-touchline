//! Full-match verification of the private planning overlay under explicit virtual seeds.
//! Same-day alignment is test-only and never establishes live fixture prediction.
use ftag_editor::{planning_capture::Snapshot,planning_preparation,editor::Session,format,roster::Value};
use std::{path::PathBuf,io::{self,Read}};
fn member<'a>(v:&'a Value,key:&str)->Option<&'a Value>{match v {Value::Object(fields)|Value::Table(fields)=>fields.iter().find(|(k,_)|k==key).map(|(_,v)|v),_=>None}}
fn normal(v:&Value)->Value {match v {Value::Object(v)|Value::Table(v)=>Value::Object(v.iter().map(|(k,v)|(k.clone(),normal(v))).collect()),_=>v.clone()}}
fn decode(s:&format::Save,id:u32)->Result<Value,String>{let id=s.follow(id)?;Ok(match s.value(id)? {
 format::Value::Empty=>Value::Null,format::Value::Number(n)=>Value::Number(*n as f64),
 format::Value::Bytes(2|3,_)=>Value::Text(s.string(id)?),format::Value::Bytes(4,_)|format::Value::Sparse(_,_)=>Value::Vector(s.vector(id)?),
 format::Value::Map(ids,keys)=>Value::Object(ids.iter().zip(keys).map(|(id,k)|Ok((k.clone(),decode(s,*id)?))).collect::<Result<Vec<_>,String>>()?),
 _=>return Err("Unexpected noncanonical overlay record".into()),
})}
fn main()->Result<(),String>{
 let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);let mut original=Session::open(path)?;
 let source_file_bytes=original.save.bytes.clone();
 let mut text=String::new();io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
 let observed:Snapshot=serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 // Test-only same-day fixture. The actual mismatched-date read is retained
 // separately as a rejection; never describe this branch as native parity.
 let synthetic_date_alignment=std::env::args().any(|a|a=="--align-date-for-test");
 if synthetic_date_alignment {
  let s=&original.save;let campaign=*s.roots.get("campaign").ok_or("Missing campaign")?;
  let day=s.field(s.field(campaign,"calendar")?,"world")?;let mut changes=std::collections::BTreeMap::new();
  for (key,n) in [("year",observed.date.year),("month",observed.date.month as i32),("day",observed.date.day as i32)] {changes.insert(s.follow(s.field(day,key)?)?,format::number_value(n as f32));}
  original=Session::from_bytes(original.path.clone(),s.rebuild(&changes,&[])?)?;
 }
 let original_bytes=original.save.bytes.clone();let original_fingerprint=original.fingerprint.clone();
 let binding=planning_preparation::bind(&original,&observed)?;
 for side in 0..2 {
  let Value::Object(fields)=&observed.teams[side] else{return Err("Expected planning team object".into());};
  for (key,value) in fields {
   let decoded=decode(&binding.session.save,binding.session.save.field(binding.teams[side],key)?)?;
   if normal(value)!=decoded {return Err(format!("Planning overlay differs at side {side}, field {key}"));}
  }
  for key in ftag_editor::planning_capture::TEAM_FIELDS {
   if !fields.iter().any(|(k,_)|k==key) && binding.session.save.field(binding.teams[side],key).is_ok() {return Err(format!("Stale planning field retained at side {side}: {key}"));}
  }
 }
 if let Some(Value::Object(fields))=&observed.manager {for (key,value) in fields {
  if normal(value)!=decode(&binding.session.save,binding.session.save.field(binding.session.manager,key)?)? {return Err(format!("Manager overlay differs at {key}"));}
 }}
 let mut changed=observed.clone();changed.date.day=if changed.date.day==1 {2}else{1};
 if planning_preparation::bind(&original,&changed).is_ok(){return Err("Different-date capture accepted".into());}
 let mut changed=observed.clone();
 let Some(Value::Object(fields))=&mut changed.manager else{return Err("Missing captured manager".into());};
 fields.iter_mut().find(|(k,_)|k=="ability_seed").ok_or("Missing manager seed")?.1=Value::Number(-1.);
 if planning_preparation::bind(&original,&changed).is_ok(){return Err("Different campaign seed accepted".into());}
 let mut changed=observed.clone();let Some(Value::Object(fields))=&mut changed.manager else{unreachable!()};
 fields.iter_mut().find(|(k,_)|k=="surname").ok_or("Missing manager surname")?.1=Value::Text("Different manager".into());
 if planning_preparation::bind(&original,&changed).is_ok(){return Err("Different manager accepted".into());}
 let mut changed=observed.clone();changed.profile.id=if changed.profile.id==0 {1}else{0};
 if planning_preparation::bind(&original,&changed).is_ok(){return Err("Different profile accepted".into());}
 if original.save.bytes!=original_bytes || original.fingerprint!=original_fingerprint{return Err("Original editor session changed".into());}
 if std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Source save file changed during verification".into());}
 use ftag_editor::{planning_advisor::{Registry,Request},simulation_save as save,simulation::Rules,match_policy::Policy};
 let mut registry=Registry::default();let handle=registry.capture(&original,&observed)?;
 let request_value=serde_json::json!({"capture":handle.capture,"seeds":{"action_seed":11475,"global_seed":771,"tour":1},"priority":"balanced","health_candidate":true,"formation_candidate":true,"follow_refinement":"broad"});
 let mut request:Request=serde_json::from_value(request_value.clone()).map_err(|e|e.to_string())?;
 let mut injected=request_value.clone();injected["teams"]=serde_json::json!([1,2]);
 if serde_json::from_value::<Request>(injected).is_ok() {return Err("Caller supplied teams accepted".into());}
 let mut injected=request_value;injected["state"]=serde_json::json!({});
 if serde_json::from_value::<Request>(injected).is_ok() {return Err("Caller supplied state accepted".into());}
 if registry.validate(&original,&observed,"forged").is_ok(){return Err("Forged handle accepted".into());}
 let mut changed=observed.clone();changed.process_id+=1;
 if registry.job(&original,&changed,&request).is_ok(){return Err("Changed process accepted".into());}
 let mut changed=observed.clone();changed.date.day=if changed.date.day==1 {2}else{1};
 if registry.job(&original,&changed,&request).is_ok(){return Err("Changed date accepted".into());}
 let mut changed=observed.clone();changed.teams.swap(0,1);
 if registry.job(&original,&changed,&request).is_ok(){return Err("Changed squads accepted".into());}
 let mut changed=observed.clone();changed.manager=None;
 if registry.job(&original,&changed,&request).is_ok(){return Err("Changed manager accepted".into());}
 let unaligned=Session::open(original.path.clone())?;
 if registry.job(&unaligned,&observed,&request).is_ok(){return Err("Changed loaded save accepted".into());}
 let next=registry.capture(&original,&observed)?;
 if next.capture==handle.capture || registry.job(&original,&observed,&request).is_ok(){return Err("Superseded handle accepted".into());}
 request.capture=next.capture;
 let job=registry.job(&original,&observed,&request)?;
 let state=job.prepare()?;let digest=ftag_editor::match_checkpoint::state_digest(&state)?;
 let direct=save::prepare_observed_seeded_match(&binding.session,binding.teams,request.seeds,&request.context,true)?;
 if digest!=ftag_editor::match_checkpoint::state_digest(&direct)?{return Err("Owned preparation differs from direct native bridge".into());}
 let base=&state.manager_motivation.as_ref().ok_or("Missing manager")?.preparation.as_ref().ok_or("Missing preparation base")?.base;
 let expected=ftag_editor::draw_forecast::Generator::from_native_seed(request.seeds.global_seed);
 if serde_json::to_vec(&base.contact_context.campaign_generator).unwrap()!=serde_json::to_vec(&expected).unwrap() {return Err("NPC preparation consumed global draws before talks".into());}
 let mut retained_players=0;
 for side in 0..2 {
  let Value::Object(players)=member(&observed.teams[side],"list").ok_or("Missing observed list")? else{return Err("Missing observed list".into());};
  let roster=base.contact_context.restarts[side].roster.as_ref().ok_or("Missing base roster")?;
  if players.len()!=roster.players.len(){return Err("Captured roster size changed".into());}
  for ((_,observed),prepared) in players.iter().zip(&roster.players) {
   for key in ["placement","energy","card","trauma"] {
    if member(observed,key).map(normal)!=member(prepared,key).map(normal) {return Err(format!("Captured {key} changed before talks, side {side}"));}
   }
   retained_players+=1;
  }
 }
 let mut no_talks=request.clone();no_talks.manager_decisions=false;
 let no_talks=registry.job(&original,&observed,&no_talks)?.prepare()?;
 let (draw,global,_)=save::KickoffSeeds{action_seed:request.seeds.action_seed,campaign_seed:request.seeds.global_seed}.initialize()?;
 let direct_no_talks=save::prepare_match(&binding.session,binding.teams,&draw,&global,save::Preparation::Saved,&request.context)?;
 if serde_json::to_vec(&no_talks.contact_context).unwrap()!=serde_json::to_vec(&direct_no_talks.contact_context).unwrap() || serde_json::to_vec(&no_talks.scene).unwrap()!=serde_json::to_vec(&direct_no_talks.scene).unwrap() {return Err("Captured initialization differs from saved-squad initialization".into());}
 let mut opener=request.clone();opener.context.league=Some(ftag_editor::simulation_context::LeagueFixture::SeasonStart);
 if registry.job(&original,&observed,&opener)?.prepare().is_ok(){return Err("Captured season reset accepted".into());}
 let response=job.advise()?;
 registry.validate(&original,&observed,&request.capture)?;
 if response.capture!=request.capture || response.fingerprint!=handle.fingerprint || !response.advice.follow.as_ref().is_some_and(|f|f.scored) {return Err("Incorrect owned advice identity or incomplete outcome".into());}
 let mut replays=vec![];
 for plan in std::iter::once(&response.advice.selected).chain(response.advice.baseline.iter()) {
  let deployed=ftag_editor::simulation_search::deploy(&state,&plan.strategy)?;
  let mut rules=Rules::default();plan.strategy.configure_rules(&mut rules);
  let policy=Policy{label:"Owned planning advice independent replay".into(),policy:plan.strategy.policy.clone(),objectives:plan.strategy.objectives,management:plan.strategy.management};
  let replay=ftag_editor::follow_simulation::run(&deployed,&rules,&policy,response.advice.scoring_objectives,true)?;
  if replay.utility!=Some(plan.utility) || replay.game.score!=plan.score || serde_json::to_value(&replay.game.metrics[0]).unwrap()!=serde_json::to_value(&plan.metrics).unwrap() || !replay.game.complete || replay.game.failure.is_some() {return Err("Owned advice differs from independent full Follow replay".into());}
  if replay.game.state.manager_motivation.as_ref().is_none_or(|m|m.boundaries.len()!=2) || replay.advisor.native_decisions==0 || replay.advisor.human_decisions==0 {return Err("Missing managed native/human full match coverage".into());}
  replays.push(replay);
 }
 if replays.len()!=2 || digest!=ftag_editor::match_checkpoint::state_digest(&state)?{return Err("Missing replay or changed kickoff".into());}
 registry.capture(&original,&observed)?;
 if registry.validate(&original,&observed,&request.capture).is_ok(){return Err("Capture refresh during evaluation accepted".into());}
 if original.save.bytes!=original_bytes || original.fingerprint!=original_fingerprint || std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Planning simulation changed the source session or file".into());}
 println!("{}",serde_json::json!({"synthetic_date_alignment":synthetic_date_alignment,"source_save_file_unchanged":true,"original_session_unchanged":true,"native_preparation_exact":true,"captured_players_retained":retained_players,"npc_preparation_repeated":false,"pre_manager_global_unchanged":true,"unmanaged_initialization_exact":true,"season_reset_rejected":true,"kickoff_unchanged":true,"rejections":["injected teams","injected state","forged token","changed process","changed date","changed squads","changed manager","changed loaded save","superseded token","capture refreshed during evaluation"],"response":response,"initial_state":state,"independent_replays":replays}));Ok(())
}
