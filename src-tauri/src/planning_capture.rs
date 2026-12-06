//! Observed campaign Opponent-screen squads, before tactical startup exists.
//! It can retain the global entry RNG; match/AI startup is not initialized yet.
use crate::{format::Result,roster::Value,live_fixture::{Club,Date}};
use serde::{Serialize,Deserialize};
pub const TEAM_FIELDS:&[&str]=&["name","country","id","order","ai_favorites","ai_motivation","trainers","native","aspiration","rdays","formation_backup","config_difficult_start","last_match","number12","check_squad","national_power","trophy","trauma_age","config_ironman","config_instant_energy","national_team"];
pub const TEAM_DECISION_FIELDS:&[&str]=&["motivation"];
pub const MANAGER_DECISION_FIELDS:&[&str]=&["ability","motivating"];
pub const MATCH_SETTING_FIELDS:&[&str]=&["action_duration","giftedness","low_random","even_rng","easy_start","difficult_start","limited_formation"];
fn zero(version:&u8)->bool {*version==0}
/// Owner facts only: this read does not certify a planning or halftime boundary.
#[derive(Clone,Serialize,Deserialize)]
pub struct ManagerInputs {pub process_id:u32,pub profile:Club,pub match_active:bool,
 pub manager:Value,pub team_motivation:Option<Value>}
#[derive(Clone,Serialize,Deserialize)]
pub struct Snapshot {pub process_id:u32,pub date:Date,pub competition_hint:String,pub profile:Club,pub teams:[Value;2],
 /// Live match rules may have changed since the loaded save was written.
 #[serde(default,skip_serializing_if="Option::is_none")]pub match_settings:Option<Value>,
 /// Version one records presence AND absence of optional manager/talk inputs.
 /// Legacy captures did not observe them and must not erase saved values.
 #[serde(default,skip_serializing_if="zero")] pub decision_inputs_version:u8,
 #[serde(default,skip_serializing_if="Option::is_none")] pub global_generator:Option<crate::draw_forecast::Generator>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub startup_weather:Option<crate::startup_weather::Captured>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub startup_notes:Option<crate::startup_notes::Captured>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub startup_network:Option<crate::startup_network::Captured>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub startup_host:Option<crate::startup_host::Captured>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub startup_warning:Option<String>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub manager:Option<Value>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub fixture:Option<crate::planning_fixture::Facts>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub fixture_warning:Option<String>}
impl Snapshot {
 /// Virtual comparisons explicitly choose their rolls. Idle global-RNG drift
 /// must not invalidate otherwise unchanged captured squads or fixture facts.
 pub fn virtual_binding_bytes(&self)->Result<Vec<u8>> {
  let mut value=self.clone();value.global_generator=None;value.startup_weather=None;value.startup_notes=None;value.startup_network=None;value.startup_host=None;value.startup_warning=None;
  serde_json::to_vec(&value).map_err(|e|e.to_string())
 }
 pub fn identities(&self)->Result<[Club;2]> {
  let read=|team:&Value|->Result<Club>{let id=team.required("id")?.number()?;
   if !id.is_finite() || id<0. || id.fract()!=0. || id as f64>u32::MAX as f64{return Err("Invalid planning club identity".into());}
   Ok(Club{country:team.required("country")?.text().ok_or("Missing planning country")?.into(),id:id as u32})};
  let clubs=[read(&self.teams[0])?,read(&self.teams[1])?];
  if clubs[0]==clubs[1] || clubs[0]!=self.profile{return Err("Planning screen does not show the active profile against one opponent".into());}
  Ok(clubs)
 }
 pub fn validate(&self)->Result<()> {
  if let Some(settings)=&self.match_settings {crate::simulation_save::CampaignSettings::resolve(settings)?;}
  if self.decision_inputs_version>1 {return Err("Unsupported planning decision-input capture version".into());}
  if let Some(notes)=&self.startup_notes {notes.validate()?;}
  if let Some(host)=&self.startup_host {host.validate()?;}
  if let Some(network)=&self.startup_network {network.validate()?;}
  if let Some(generator)=&self.global_generator {generator.validate()?;}
  if let Some(weather)=&self.startup_weather {
   weather.validate(self.fixture.as_ref().ok_or("Captured weather startup requires its scheduled fixture")?)?;
  }
  self.identities()?;
  if let Some(fixture)=&self.fixture {
   fixture.summary(&self.identities()?)?;
   if fixture.raw.competition!=self.competition_hint{return Err("Scheduled competition disagrees with the displayed planning screen".into());}
  }
  for team in &self.teams {
   let Value::Object(players)=team.required("list")? else{return Err("Invalid planning squad list".into());};
   if !(11..=256).contains(&players.len()){return Err("Planning squad size is unsupported".into());}
   let mut occupied=std::collections::BTreeSet::new();let mut active=0;
   for (_,player) in players {
    let placement=player.placement()?;
    if placement.len()!=2 || placement.iter().any(|v|!v.is_finite() || v.fract()!=0.) {return Err("Invalid planning placement".into());}
    if placement[1]>=0. {
     if !(0. ..=6.).contains(&placement[0]) || !(0. ..=11.).contains(&placement[1]) || !occupied.insert((placement[0] as i32,placement[1] as i32)){return Err("Invalid or overlapping planning formation".into());}
     active+=1;
    }
   }
   if active!=11{return Err("Planning comparison needs eleven starting players on each side".into());}
  }
  Ok(())
 }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn virtual_binding_ignores_only_the_entry_generator() {
  let mut a=Snapshot{match_settings:None,decision_inputs_version:0,process_id:1,date:Date{year:2026,month:7,day:1},competition_hint:"amateur".into(),
   profile:Club{country:"poland".into(),id:0},teams:[Value::Null,Value::Null],manager:None,fixture:None,fixture_warning:None,global_generator:None,startup_weather:None,startup_notes:None,startup_network:None,startup_host:None,startup_warning:None};
  let legacy=a.virtual_binding_bytes().unwrap();assert!(!String::from_utf8(legacy.clone()).unwrap().contains("global_generator"));
  a.global_generator=Some(crate::draw_forecast::Generator::from_native_seed(77));assert_eq!(a.virtual_binding_bytes().unwrap(),legacy);
  a.startup_notes=Some(crate::startup_notes::Captured{is_single:true,pending_trauma:1,pending_card:2});assert_eq!(a.virtual_binding_bytes().unwrap(),legacy);
  a.startup_host=Some(crate::startup_host::Captured{storage:vec![3],other:vec![4]});assert_eq!(a.virtual_binding_bytes().unwrap(),legacy);
  let mut b=a.clone();b.global_generator.as_mut().unwrap().index+=1;assert_eq!(a.virtual_binding_bytes().unwrap(),b.virtual_binding_bytes().unwrap());
  b.competition_hint="premier".into();assert_ne!(a.virtual_binding_bytes().unwrap(),b.virtual_binding_bytes().unwrap());
 }
 #[test]
 fn decision_inputs_are_bound_even_when_the_entry_rng_is_ignored() {
  let mut a=Snapshot{match_settings:None,decision_inputs_version:1,process_id:1,date:Date{year:2026,month:7,day:1},competition_hint:"amateur".into(),
   profile:Club{country:"poland".into(),id:0},teams:[Value::Object(vec![]),Value::Object(vec![])],manager:Some(Value::Object(vec![])),fixture:None,fixture_warning:None,global_generator:None,startup_weather:None,startup_notes:None,startup_network:None,startup_host:None,startup_warning:None};
  let initial=a.virtual_binding_bytes().unwrap();
  let mut manager=a.manager.clone().unwrap();
  manager.put("ability",Value::Object(vec![("yell".into(),Value::Number(2.))])).unwrap();
  a.manager=Some(manager);assert_ne!(initial,a.virtual_binding_bytes().unwrap());
  let ability=a.virtual_binding_bytes().unwrap();
  a.manager.as_mut().unwrap().put("motivating",Value::Object(vec![("important".into(),Value::Number(1.))])).unwrap();
  assert_ne!(ability,a.virtual_binding_bytes().unwrap());
  let history=a.virtual_binding_bytes().unwrap();
  a.teams[0].put("motivation",Value::Object(vec![("id".into(),Value::Text("yell".into())),("level".into(),Value::Number(1.))])).unwrap();
  assert_ne!(history,a.virtual_binding_bytes().unwrap());
  let before=a.virtual_binding_bytes().unwrap();
  a.match_settings=Some(Value::Object(vec![("low_random".into(),Value::Number(2.))]));
  assert_ne!(before,a.virtual_binding_bytes().unwrap());
  a.decision_inputs_version=2;assert!(a.validate().is_err());
 }
}
