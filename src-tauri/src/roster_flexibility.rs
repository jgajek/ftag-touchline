//! Read-only opponent pool for season roster planning; no fixture/RNG advances.
use crate::{editor::{Session,Player,Skill},format::{Result,Value},simulation_save::Club};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub struct Footballer {
 pub id:u32,pub name:String,pub class:f32,pub class_star:Option<f32>,pub class2:Option<f32>,
 pub secondary_classes:Vec<String>,pub attributes:Vec<f32>,pub giftedness:Option<f32>,
 pub precision_goalkeeper_potential:Option<u32>,pub ordinary_interception_potential:u32,pub skills:Vec<Skill>,pub energy:f32,pub health:crate::player_rules::Health,
}
impl From<Player> for Footballer {
 fn from(p:Player)->Self {let ordinary_interception_potential=ordinary_interception_reference(&p);let precision_goalkeeper_potential=if p.class==0. {p.class_star.filter(|x|x.is_finite()&&*x>=0.&&*x<=2.&&x.fract()==0.).map(|tier|precision_keeper_reference(p.attributes[2] as f64,tier as u8))}else{None};Self{id:p.id,name:p.name,class:p.class,class_star:p.class_star,class2:p.class2,
  secondary_classes:p.secondary_classes,attributes:p.attributes,giftedness:p.giftedness,
  precision_goalkeeper_potential,ordinary_interception_potential,skills:p.skills,energy:p.energy,health:p.health}}
}
/// Direct ordinary-pass interception, full energy and neutral conditions.
/// Include an earned DM's in-zone Interception-4 defensive bonus, if available.
pub fn ordinary_interception_reference(p:&Player)->u32 {
 let dm=p.class_star==Some(2.)&&(p.secondary_classes.iter().any(|c|c=="DM")||p.secondary_classes.is_empty()&&p.class2==Some(11.));
 let interception=p.skills.iter().filter(|s|s.id=="skill_intercept").map(|s|s.level as u8).max().unwrap_or(0);
 let position=if dm {(0..12).flat_map(|x|(0..7).map(move|y|[x,y])).find(|pos|crate::match_attributes::class_zone("dm",1,*pos)).unwrap_or([6,3])}else{[6,3]};
 let attributes=crate::match_attributes::NativeAttributes{base:[1.,1.,p.attributes[2] as f64,1.],class:if dm{"dm"}else{"df"}.into(),tier:2,team:1,position,interception,..Default::default()};
 crate::native_math::attribute_roll(attributes.with_patches(100.,"normal",&[])[2],1.)
}
/// Full-energy goalkeeper on the goal square, neutral conditions. Uses the
/// native class patch and precision-shot defensive factor; no RNG is consumed.
pub fn precision_keeper_reference(defence:f64,tier:u8)->u32 {
 let attributes=crate::match_attributes::NativeAttributes{base:[1.,1.,defence,1.],
  class:"gk".into(),tier,goalkeeper:true,team:1,position:[11,3],..Default::default()};
 let patches=attributes.goalkeeper_patch().into_iter().collect::<Vec<_>>();
 let values=attributes.with_patches(100.,"normal",&patches);
 static RULES:std::sync::OnceLock<serde_json::Value>=std::sync::OnceLock::new();
 let rules=RULES.get_or_init(||serde_json::from_str(include_str!("../data/ordinary-shots.json")).unwrap());
 crate::native_math::attribute_roll(values[2],rules["precision"]["normal"]["gk"].as_f64().unwrap())
}
#[derive(Serialize)]
pub struct Opponent {pub id:u32,pub name:String,pub scope:String,pub players:Vec<Footballer>}
#[derive(Serialize)]
pub struct Pool {
 pub path:String,pub fingerprint:String,pub profile_team:u32,pub division:Option<String>,
 pub rng_settings:Option<crate::simulation_save::CampaignSettings>,pub opponents:Vec<Opponent>,pub clubs:Vec<Club>,pub warnings:Vec<String>,
}
pub fn opponents(session:&Session,additional:&[u32])->Result<Pool> {
 if additional.len()>64 {return Err("Choose at most 64 additional likely opponents".into());}
 let s=&session.save;let human=s.follow(session.team)?;
 let clubs=crate::simulation_save::clubs(session)?;
 let mut warnings=vec![];
 let rng_settings=match crate::simulation_save::campaign_settings(session){Ok(s)=>Some(s),Err(e)=>{warnings.push(format!("Shooting investment checks unavailable: {e}"));None}};
 let mut division=None;let mut ids=BTreeSet::new();
 match session.domestic_league() {
  Ok(league)=>{
   division=league.clubs.iter().find(|c|c.id==human).map(|c|c.level.clone());
   if let Some(level)=&division {ids.extend(league.clubs.iter().filter(|c|&c.level==level&&c.id!=human).map(|c|c.id));}
   else {warnings.push("Current division could not be identified; select likely opponents explicitly.".into());}
  },
  Err(error)=>warnings.push(format!("League opponent pool unavailable: {error}. Select likely opponents explicitly.")),
 }
 let league_ids=ids.clone();
 for id in additional {
  let id=s.follow(*id)?;
  if id==human || !clubs.iter().any(|c|c.id==id) {return Err("Choose a simulated opponent club from this save".into());}
  ids.insert(id);
 }
 let mut opponents=vec![];
 for id in ids {
  let club=clubs.iter().find(|c|c.id==id).ok_or("League opponent lacks a simulated roster")?;
  let Value::Map(roster,_)=s.value(s.field(id,"list")?)? else{return Err("Unsupported opponent roster".into());};
  let players=roster.iter().map(|p|session.player(s.follow(*p)?).map(Footballer::from)).collect::<Result<Vec<_>>>()?;
  opponents.push(Opponent{id,name:club.name.clone(),scope:if league_ids.contains(&id){"league"}else{"selected"}.into(),players});
 }
 Ok(Pool{path:session.path.to_string_lossy().into(),fingerprint:crate::saved_preparation::fingerprint(session),
  profile_team:human,division,rng_settings,opponents,clubs,warnings})
}
