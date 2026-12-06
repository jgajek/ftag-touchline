//! Constructed observed-setup initialization and actual product Follow verification; no native game writes.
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
 use ftag_editor::{planning_advisor::{Registry,Request},planning_fixture::Facts,live_fixture::{Raw,Cup,Row},simulation::Rules,match_policy::Policy};
 let mut cases=vec![];
 for (human_home,played,gap) in [(true,3.,3.),(false,3.,4.),(true,5.,3.),(false,5.,3.)] {
  let cup=true;
  let mut with=observed.clone();with.competition_hint=if cup {"main_cup"}else{"amateur"}.into();
  let participants=with.identities()?;let mut setup=participants.clone();if !human_home {setup.swap(0,1);}
  let tour=if cup {Value::Text("group4".into())}else{Value::Number(0.)};
  let raw=Raw{competition:with.competition_hint.clone(),date:with.date,match_tour:tour.clone(),setup,
   cup:cup.then(||Cup{group_progress:Some(ftag_editor::manager_motivation::CupGroup::Matching{teams:4,played,points:[5.,5.+gap]}),round:tour,part_count:1,away_goals:false,group:true,start_date_shared:true,teams:participants.to_vec(),rows:vec![Row{teams:[0,1],score0:None,date:None}]})};
  with.fixture=Some(Facts::capture(raw,Some(&Value::Text(if cup {"snow"}else{"rain"}.into())),&participants)?);
  let mut registry=Registry::default();let handle=registry.capture(&original,&with)?;
  let request:Request=serde_json::from_value(serde_json::json!({"capture":handle.capture,"seeds":{"action_seed":11475,"global_seed":771,"tour":999},"context":{"competition":"premier","weather":"hot"},"use_observed_fixture":true,"manager_decisions":true,"health_candidate":false,"follow_refinement":"reserves"})).map_err(|e|e.to_string())?;
  let job=registry.job(&original,&with,&request)?;let initial=job.prepare()?;let digest=ftag_editor::match_checkpoint::state_digest(&initial)?;
  let side=usize::from(!human_home);
  if initial.sides!=if human_home {[0,1]}else{[1,0]} || ftag_editor::simulation_search::human_side(&initial)?!=side || initial.scene.weather!=if cup {"snow"}else{"rain"} {return Err("Observed orientation or weather was ignored".into());}
  if initial.native_ai_snapshot.as_ref().is_none_or(|ai|!ai.teams[1-side].automatic || ai.teams[side].automatic) || !initial.contact_context.restarts[0].first_move {return Err("Incorrect native kickoff/controller ownership".into());}
  let manager=initial.manager_motivation.as_ref().ok_or("Missing observed manager")?;
  if cup {
   let context=initial.cup.as_ref().ok_or("Missing observed cup")?;
   if context.setup_clubs!=initial.sides || manager.cup.as_ref().is_none_or(|c|c.lost_first_match) {return Err("Observed cup prior result was assigned to the wrong opponent".into());}
  }else if manager.league.as_ref().is_some_and(|l|l.tour!=0.) {return Err("Observed round zero was ignored".into());}
  let facts=manager.cup.as_ref().ok_or("Missing group manager facts")?;
  let chance=ftag_editor::manager_motivation::cup_chances(facts)?;
  let expected=if gap>3. {0.} else if played==5. {0.5} else {0.3};
  if chance.ordinary!=expected || chance.important!=0. {return Err("Observed group did not control native manager chances".into());}
  match facts.group.as_ref() {
   Some(ftag_editor::manager_motivation::CupGroup::Matching{teams:4,played:n,points}) if *n==played && *points==if human_home {[5.,5.+gap]}else{[5.+gap,5.]}=>{},
   _=>return Err("Observed group points or original-home count were reoriented incorrectly".into()),
  }
  let base=&manager.preparation.as_ref().ok_or("Missing pristine base")?.base;
  let mut retained_players=0;
  for logical in 0..2 {
   let physical=if human_home {logical}else{1-logical};
   let Value::Object(team)=&with.teams[logical] else{return Err("Missing observed team".into());};
   let Value::Object(players)=&team.iter().find(|(k,_)|k=="list").ok_or("Missing observed list")?.1 else{return Err("Invalid observed list".into());};
   let roster=base.contact_context.restarts[physical].roster.as_ref().ok_or("Missing pristine roster")?;
   if players.len()!=roster.players.len() || base.contact_context.game.teams[physical].profile!=(logical==0) {return Err("Wrong medical or roster assignment".into());}
   let rate=ftag_editor::sporting_anger::rate(true,&with.competition_hint,physical==0)?;
   if roster.reload.as_ref().is_none_or(|r|r.anger_rate!=rate) {return Err("Wrong original-home Motivation rate".into());}
   for ((_,a),b) in players.iter().zip(&roster.players) {
    let read=|v:&Value,key:&str|->Option<Value>{match v {Value::Object(fields)|Value::Table(fields)=>fields.iter().find(|(k,_)|k==key).map(|(_,v)|normal(v)),_=>None}};
    for key in ["placement","energy","card","trauma"] {if read(a,key)!=read(b,key){return Err(format!("Observed {key} changed before talks"));}}
    retained_players+=1;
   }
  }
  let expected=ftag_editor::draw_forecast::Generator::from_native_seed(request.seeds.global_seed);
  if base.contact_context.campaign_generator!=expected {return Err("NPC preparation consumed global draws".into());}
  let response=job.advise()?;
  if response.observed_fixture.as_ref().is_none_or(|f|f.human_home!=human_home) || !response.advice.follow.as_ref().is_some_and(|f|f.scored) || response.advice.human_side as usize!=side || !cup && response.seeds.tour!=0 {return Err("Observed product advice was not fully scored or bound to its settings".into());}
  let mut replays=vec![];
  for plan in std::iter::once(&response.advice.selected).chain(response.advice.baseline.iter()) {
   let deployed=ftag_editor::simulation_search::deploy(&initial,&plan.strategy)?;let mut rules=Rules::default();plan.strategy.configure_rules(&mut rules);
   let policy=Policy{label:"Observed setup independent full Follow replay".into(),policy:plan.strategy.policy.clone(),objectives:plan.strategy.objectives,management:plan.strategy.management};
   let replay=ftag_editor::follow_simulation::run(&deployed,&rules,&policy,response.advice.scoring_objectives,true)?;
   if !replay.game.complete || replay.game.failure.is_some() || replay.utility!=Some(plan.utility) || replay.game.score!=plan.score || serde_json::to_value(&replay.game.metrics[0]).unwrap()!=serde_json::to_value(&plan.metrics).unwrap() || serde_json::to_value(&replay.game.cup_result).unwrap()!=serde_json::to_value(&plan.cup_result).unwrap() {return Err("Observed advice disagrees with an independent full Follow match".into());}
   if replay.game.state.manager_motivation.as_ref().is_none_or(|m|m.boundaries.len()!=2) || replay.advisor.native_decisions==0 || replay.advisor.human_decisions==0 {return Err("Missing managed native full-match coverage".into());}
   replays.push(replay);
  }
  if replays.len()!=2 || ftag_editor::match_checkpoint::state_digest(&initial)?!=digest {return Err("Missing replay or changed kickoff".into());}
  registry.validate(&original,&with,&request.capture)?;
  cases.push(serde_json::json!({"human_home":human_home,"cup":cup,"played":played,"gap":gap,"native_chances":chance,"retained_players":retained_players,"initial_state":initial,"capture":handle,"response":response,"independent_replays":replays,"initial_unchanged":true}));
 }
 if original.save.bytes!=original_bytes || std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Observed simulation changed source session or file".into());}
 println!("{}",serde_json::json!({"synthetic_date_alignment":synthetic_date_alignment,"fixture_facts_constructed":true,"source_save_unchanged":true,"cases":cases,"scheduled_rng_prediction":false,"group_progress_constructed":true}));Ok(())
}
