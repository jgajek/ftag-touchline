//! Constructed fixture-metadata ownership/compatibility checks over captured squads; no game writes.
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
 use ftag_editor::{planning_advisor::{Registry,Request},planning_fixture::Facts,live_fixture::Raw};
 let mut registry=Registry::default();let without=registry.capture(&original,&observed)?;
 if without.fixture.is_some() || serde_json::to_value(&observed).unwrap().get("fixture").is_some() {return Err("Old capture invented scheduled facts".into());}
 let request=|capture:String|->Result<Request,String>{serde_json::from_value(serde_json::json!({"capture":capture,"seeds":{"action_seed":11475,"global_seed":771,"tour":1}})).map_err(|e|e.to_string())};
 let no_metadata=registry.job(&original,&observed,&request(without.capture)?)?.prepare()?;
 let mut with=observed.clone();
 with.fixture=Some(Facts::capture(Raw{competition:with.competition_hint.clone(),date:with.date,match_tour:Value::Number(0.),setup:with.identities()?,cup:None},Some(&Value::Text("rain".into())),&with.identities()?)?);
 let handle=registry.capture(&original,&with)?;
 let summary=handle.fixture.as_ref().ok_or("Missing public fixture metadata")?;
 if !summary.human_home || summary.league_round!=Some(0) || summary.weather.is_none_or(|w|w.as_str()!="rain") {return Err("Incorrect public scheduled facts".into());}
 let r=request(handle.capture.clone())?;
 let metadata_state=registry.job(&original,&with,&r)?.prepare()?;
 if ftag_editor::match_checkpoint::state_digest(&no_metadata)?!=ftag_editor::match_checkpoint::state_digest(&metadata_state)? {return Err("Observed metadata changed the existing virtual simulation settings".into());}
 let mut rejected=vec![];
 for kind in ["round","weather","date","home/away","competition"] {
  let mut changed=with.clone();let facts=changed.fixture.as_mut().unwrap();
  match kind {"round"=>facts.raw.match_tour=Value::Number(1.),"weather"=>facts.weather=Some(ftag_editor::simulation_context::Weather::Hot),"date"=>facts.raw.date.day=if facts.raw.date.day==1 {2}else{1},"home/away"=>facts.raw.setup.swap(0,1),"competition"=>{facts.raw.competition="third".into();changed.competition_hint="third".into();},_=>unreachable!()};
  changed.validate()?;
  if registry.job(&original,&changed,&r).is_ok(){return Err(format!("Changed fixture {kind} accepted"));}rejected.push(kind);
 }
 let mut invalid=with.clone();invalid.fixture.as_mut().unwrap().raw.setup[1].id+=1;
 if registry.capture(&original,&invalid).is_ok(){return Err("Fixture for different clubs accepted".into());}
 let mut missing=observed.clone();missing.fixture_warning=Some("Scheduled metadata unavailable".into());
 let fallback=registry.capture(&original,&missing)?;
 if fallback.fixture.is_some(){return Err("Missing scheduled facts fabricated".into());}
 if original.save.bytes!=original_bytes || std::fs::read(&original.path).map_err(|e|e.to_string())?!=source_file_bytes {return Err("Source session or save changed".into());}
 println!("{}",serde_json::json!({"synthetic_date_alignment":synthetic_date_alignment,"fixture_facts_constructed":true,"source_save_unchanged":true,"old_capture_has_no_fabricated_facts":true,"summary":summary,"stale_fixture_rejections":rejected,"wrong_fixture_clubs_rejected":true,"missing_facts_not_invented":true,"virtual_simulation_unchanged":true,"scheduled_rng_prediction":false}));Ok(())
}
