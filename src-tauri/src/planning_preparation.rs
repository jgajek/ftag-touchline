//! In-memory bridge from observed campaign squads to the save-backed simulator.
//! Never changes the loaded editor Session, a save file or the running game.
use crate::{format::{self,Result},editor::Session,planning_capture::Snapshot,roster::Value};
use std::collections::{BTreeMap,BTreeSet};
pub struct Binding {pub session:Session,pub teams:[u32;2],pub original_fingerprint:String}
fn fields(value:&Value)->Result<&[(String,Value)]> {
 match value {Value::Object(v)|Value::Table(v)=>Ok(v),_=>Err("Invalid planning object".into())}
}
struct Encoder {base:usize,appended:Vec<Vec<u8>>,remaining:usize,tables:BTreeSet<u32>}
impl Encoder {
 fn value(&mut self,value:&Value,depth:usize)->Result<u32> {
  if depth>32 || self.remaining==0{return Err("Planning overlay exceeds its bounds".into());}self.remaining-=1;
  let bytes=match value {
   Value::Null=>vec![0],
   Value::Number(n) if n.is_finite() && (*n as f32).is_finite()=>format::number_value(*n as f32),
   Value::Number(_)=>return Err("Invalid planning number".into()),
   Value::Text(s)=>format::bytes_value(2,s.as_bytes()),
   Value::Vector(v) if v.len()<=4096 && v.iter().all(|n|n.is_finite())=>format::vector_value(v),
   Value::Vector(_)=>return Err("Invalid planning vector".into()),
   Value::Object(v)|Value::Table(v)=>{
    if v.len()>4096{return Err("Invalid planning collection size".into());}
    let ids=v.iter().map(|(_,v)|self.value(v,depth+1)).collect::<Result<Vec<_>>>()?;
    format::map_value(&ids,&v.iter().map(|(k,_)|k.clone()).collect::<Vec<_>>())
   },
  };
  let id=self.base.checked_add(self.appended.len()).filter(|n|*n<u32::MAX as usize).ok_or("Planning overlay too large")? as u32;
  if matches!(value,Value::Table(_)) {self.tables.insert(id);}
  self.appended.push(bytes);Ok(id)
 }
 fn overlay(&mut self,session:&Session,target:u32,observed:&Value,remove_missing:&[&str])->Result<Vec<u8>> {
  let format::Value::Map(ids,keys)=session.save.value(target)? else{return Err("Planning target is not an object".into());};
  let mut ids=ids.clone();let mut keys=keys.clone();
  for i in (0..keys.len()).rev() {
   if remove_missing.contains(&keys[i].as_str()) && !fields(observed)?.iter().any(|(k,_)|k==&keys[i]) {ids.remove(i);keys.remove(i);}
  }
  for (key,value) in fields(observed)? {
   let id=self.value(value,0)?;
   if let Some(i)=keys.iter().position(|k|k==key){ids[i]=id;}else{keys.push(key.clone());ids.push(id);}
  }
  Ok(format::map_value(&ids,&keys))
 }
}
/// Gameplay outside the captured squads/profile still comes from the same-day
/// loaded campaign. This is a virtual fixture, not initialized startup RNG.
pub fn bind(original:&Session,observed:&Snapshot)->Result<Binding> {
 observed.validate()?;let identities=observed.identities()?;let s=&original.save;
 let manager=observed.manager.as_ref().ok_or("Refresh campaign preparation to capture the manager identity")?;
 let profile=s.follow(original.team)?;
 if s.string(s.field(profile,"country")?)?!=observed.profile.country
  || s.number(s.field(profile,"id")?)? as f64!=observed.profile.id as f64 {return Err("The loaded save belongs to a different club; open the current campaign save".into());}
 for key in ["name","surname"] {
  if manager.required(key)?.text()!=Some(s.string(s.field(original.manager,key)?)?.as_str()) {return Err("The loaded save belongs to a different manager; open the current campaign save".into());}
 }
 if manager.required("ability_seed")?.number()?!=s.number(s.field(original.manager,"ability_seed")?)? {return Err("The loaded save belongs to a different campaign; open the current campaign save".into());}
 let campaign=*s.roots.get("campaign").ok_or("Missing campaign")?;
 let date=s.field(s.field(campaign,"calendar")?,"world")?;
 let saved_date=[s.number(s.field(date,"year")?)?,s.number(s.field(date,"month")?)?,s.number(s.field(date,"day")?)?];
 if saved_date!=[observed.date.year as f32,observed.date.month as f32,observed.date.day as f32] {
  return Err(format!("The campaign date differs from the loaded save. Game: {:04}-{:02}-{:02}; save: {:04.0}-{:02.0}-{:02.0}.",
   observed.date.year,observed.date.month,observed.date.day,saved_date[0],saved_date[1],saved_date[2]));
 }
 let clubs=crate::simulation_save::clubs(original)?;let mut teams=[0;2];
 for (side,identity) in identities.iter().enumerate() {
  let matches=clubs.iter().filter(|club|club.country==identity.country && s.field(club.id,"id").and_then(|n|s.number(n)).is_ok_and(|id|id as f64==identity.id as f64)).collect::<Vec<_>>();
  if matches.len()!=1{return Err("The displayed club cannot be identified uniquely in the loaded save".into());}
  teams[side]=s.follow(matches[0].id)?;
 }
 let mut encoder=Encoder{base:s.records.len(),appended:vec![],remaining:200_000,tables:BTreeSet::new()};let mut changes=BTreeMap::new();
 let mut team_fields=crate::planning_capture::TEAM_FIELDS.to_vec();
 if observed.decision_inputs_version==1 {team_fields.extend_from_slice(crate::planning_capture::TEAM_DECISION_FIELDS);}
 for side in 0..2 {changes.insert(teams[side],encoder.overlay(original,teams[side],&observed.teams[side],&team_fields)?);}
 let manager_fields=if observed.decision_inputs_version==1 {crate::planning_capture::MANAGER_DECISION_FIELDS}else{&[]};
 changes.insert(s.follow(original.manager)?,encoder.overlay(original,s.follow(original.manager)?,manager,manager_fields)?);
 if let Some(settings)=&observed.match_settings {
  let config=*s.roots.get("config").ok_or("Missing campaign configuration")?;
  changes.insert(s.follow(config)?,encoder.overlay(original,s.follow(config)?,settings,crate::planning_capture::MATCH_SETTING_FIELDS)?);
 }
 let bytes=s.rebuild(&changes,&encoder.appended)?;
 let mut session=Session::from_bytes(original.path.clone(),bytes)?;
 session.bind_native_tables(encoder.tables)?;
 Ok(Binding{session,teams,original_fingerprint:crate::saved_preparation::fingerprint(original)})
}
