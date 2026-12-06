//! Full-match verification of the private planning overlay under explicit virtual seeds.
//! Same-day alignment is test-only and never establishes live fixture prediction.
use ftag_editor::{planning_capture::Snapshot,planning_preparation,editor::Session,format,roster::Value};
use std::{path::PathBuf,io::{self,Read}};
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
 let mut cases=vec![];
 use ftag_editor::{simulation_save as save,simulation::Rules,match_policy::Policy,preparation_follow::{self,Mode},turn_search::Priority};
 let context=ftag_editor::simulation_context::MatchContext::default();
 for (index,strategy) in [save::Preparation::Saved,save::Preparation::Ordinary,save::Preparation::OpponentAware].into_iter().enumerate() {
  let seeds=save::OpponentPreparationSeeds{action_seed:11475,global_seed:771,tour:0};
  let state=save::prepare_managed_opponent_seeded_match(&binding.session,binding.teams,seeds,strategy,&context,None)?;
  let digest=ftag_editor::match_checkpoint::state_digest(&state)?;
  let rules=Rules::default();
  let policy=Policy{label:"Planning bridge full Follow verification".into(),policy:rules.policies[0].clone(),objectives:rules.objectives[0],management:rules.management[0]};
  let full=ftag_editor::follow_simulation::run(&state,&rules,&policy,rules.objectives[0],true)?;
  if !full.game.complete || full.game.failure.is_some() || full.utility.is_none() {return Err(format!("Planning case {index} did not finish: {}",serde_json::to_string(&full).unwrap()));}
  if full.advisor.human_decisions==0 || full.advisor.native_decisions==0 {return Err("Missing human/native decision coverage".into());}
  let mut advice=None;let mut independent_replays=0;
  if index==2 {
   let result=preparation_follow::advise(&state,Priority::Balanced,true,true,Mode::Broad)?;
   if !result.follow.as_ref().is_some_and(|f|f.scored) {return Err("Planning advisor did not score a complete match".into());}
   for plan in std::iter::once(&result.selected).chain(result.baseline.iter()) {
    let deployed=ftag_editor::simulation_search::deploy(&state,&plan.strategy)?;
    let mut rules=Rules::default();plan.strategy.configure_rules(&mut rules);
    let policy=Policy{label:"Independent planning advice replay".into(),policy:plan.strategy.policy.clone(),objectives:plan.strategy.objectives,management:plan.strategy.management};
    let replay=ftag_editor::follow_simulation::run(&deployed,&rules,&policy,result.scoring_objectives,true)?;
    if replay.utility!=Some(plan.utility) || replay.game.score!=plan.score || serde_json::to_value(&replay.game.metrics[0]).unwrap()!=serde_json::to_value(&plan.metrics).unwrap() || !replay.game.complete || replay.game.failure.is_some() {return Err("Planning advice differs from independent full Follow replay".into());}
    independent_replays+=1;
   }
   advice=Some(result);
  }
  if digest!=ftag_editor::match_checkpoint::state_digest(&state)? {return Err("Planning evaluation changed kickoff".into());}
  cases.push(serde_json::json!({"strategy":strategy,"seeds":seeds,"initial_state":state,"initial_digest":digest,"full_follow":full,"advice":advice,"independent_advice_replays":independent_replays,"kickoff_unchanged":true}));
 }
 if original.save.bytes!=original_bytes || original.fingerprint!=original_fingerprint || std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Planning simulation changed the source session or file".into());}
 println!("{}",serde_json::json!({"teams":binding.teams,"original_fingerprint":binding.original_fingerprint,"synthetic_date_alignment":synthetic_date_alignment,"source_save_file_unchanged":true,"overlay_all_captured_fields_exact":true,"manager_fields_exact":true,"original_session_unchanged":true,"different_date_rejected":true,"different_campaign_rejected":true,"different_manager_rejected":true,"different_profile_rejected":true,"cases":cases}));Ok(())
}
