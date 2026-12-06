//! Read-only native country/teamRef membership for prospective season fixtures.
use ftag_editor::{editor::Session,format::{Save,Value},simulation_save};
fn field(s:&Save,id:u32,key:&str)->Result<u32,String>{s.follow(s.field(s.follow(id)?,key)?)}
fn main()->Result<(),String>{
 let path:std::path::PathBuf=std::env::args().nth(1).ok_or("inspect_profile_division SAVE")?.into();
 let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let session=Session::open(path.clone())?;let s=&session.save;
 let human=s.follow(session.team)?;let country=s.string(field(s,human,"country")?)?;
 let root=s.follow(*s.roots.get("player_country").ok_or("Missing saved profile country")?)?;
 if s.string(field(s,root,"country")?)?!=country{return Err("Profile country identity differs from human club".into());}
 let Value::Map(clubs,_)=s.value(field(s,root,"teams")?)? else{return Err("Invalid country club list".into());};
 let clubs=clubs.iter().map(|id|s.follow(*id)).collect::<Result<Vec<_>,_>>()?;
 let index=clubs.iter().position(|id|*id==human).ok_or("Profile team absent from country")?;
 let levels=field(s,field(s,root,"league")?,"levels")?;
 let Value::Map(levels,names)=s.value(levels)? else{return Err("Invalid saved divisions".into());};
 let catalog=simulation_save::clubs(&session)?;let mut found=vec![];
 for (level,name) in levels.iter().zip(names){
  let capacity=s.number(field(s,*level,"capacity")?)?;if capacity==0.{continue;}
  let refs=s.vector(field(s,field(s,*level,"status")?,"teamRef")?)?;
  if !refs.contains(&(index as f32)){continue;}
  if refs.len()!=capacity as usize{return Err("Division membership differs from capacity".into());}
  let mut members=vec![];
  for n in refs {
   if !n.is_finite() || n.fract()!=0. || n<0. || n>=clubs.len() as f32{return Err("Invalid native country index".into());}
   let id=clubs[n as usize];let club=catalog.iter().find(|c|c.id==id).ok_or("Division club missing from catalog")?;
   members.push(serde_json::json!({"country_index":n,"club":club}));
  }
  let status=field(s,*level,"status")?;
  let scalars=match s.value(status)? {Value::Map(ids,keys)=>keys.iter().zip(ids).filter_map(|(k,id)|s.number(*id).ok().map(|n|(k.clone(),n))).collect::<std::collections::BTreeMap<_,_>>(),_=>Default::default()};
  let status_fields=match s.value(status)? {Value::Map(_,keys)=>keys.clone(),_=>vec![]};
  let round_id=field(s,status,"round")?;
  let round=match s.value(round_id)? {
   Value::Number(n)=>serde_json::json!(n),
   Value::Bytes(4,_)|Value::Sparse(_,_)=>serde_json::json!(s.vector(round_id)?),
   Value::Map(ids,keys)=>serde_json::json!(keys.iter().zip(ids).filter_map(|(k,id)|s.number(*id).ok().map(|n|(k.clone(),n))).collect::<std::collections::BTreeMap<_,_>>()),
   v=>serde_json::json!({"unsupported_record":format!("{v:?}")}),
  };
  found.push(serde_json::json!({"division":name,"capacity":capacity,"members":members,"status_fields":status_fields,"status_scalars":scalars,"round":round}));
 }
 if found.len()!=1{return Err("Profile division membership is absent or ambiguous".into());}
 if bytes!=std::fs::read(&path).map_err(|e|e.to_string())? || bytes!=s.bytes{return Err("Read-only inspector changed source".into());}
 println!("{}",serde_json::json!({"profile_team":human,"country":country,"divisions":found,"source_unchanged":true}));Ok(())
}
