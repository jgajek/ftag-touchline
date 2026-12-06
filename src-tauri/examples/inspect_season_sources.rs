//! Read-only inventory of real saved season dates, energy and league contexts.
use ftag_editor::{editor::Session,simulation_save,preparation_context};
use std::{io::{self,Read},path::PathBuf};use sha2::{Digest,Sha256};
fn inspect(path:PathBuf)->Result<serde_json::Value,String> {
 let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let s=Session::open(path.clone())?;let v=s.snapshot()?;
 let clubs=simulation_save::clubs(&s)?;let human=s.save.follow(s.team)?;let mut context=None;let mut errors=std::collections::BTreeSet::new();
 for club in clubs.iter().filter(|c|c.id!=human && c.country==v.country) {
  match preparation_context::from_save(&s.save,[human,club.id]) {
   Ok(c) if c.standings.ai_position>=0 && c.standings.human_position>=0=>{context=Some(serde_json::json!({"opponent":club,"context":c}));break;},
   Ok(_)=>{},
   Err(e)=>{errors.insert(e);},
  }
 }
 let players=v.players.iter().map(|p|serde_json::json!({"id":p.id,"name":p.name,"energy":p.energy,"class":p.class,"class_star":p.class_star})).collect::<Vec<_>>();
 if bytes!=s.save.bytes || std::fs::read(&path).map_err(|e|e.to_string())?!=bytes {return Err("Season inventory changed source".into());}
 Ok(serde_json::json!({"path":path,"sha256":format!("{:x}",Sha256::digest(&bytes)),"profile_team":human,"club":v.team,"country":v.country,"date":v.date,"players":players,"league_context":context,"context_errors":errors,"source_unchanged":true}))
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let paths:Vec<PathBuf>=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 if paths.is_empty() || paths.len()>24 {return Err("Declare one to twenty-four existing saves".into());}
 let rows=paths.into_iter().map(|p|match inspect(p.clone()){Ok(v)=>v,Err(e)=>serde_json::json!({"path":p,"error":e})}).collect::<Vec<_>>();
 println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);Ok(())
}
