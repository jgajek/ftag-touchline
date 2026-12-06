//! Bounded read-only ownership-graph audit for ordinary saved-club preparation.
use ftag_editor::{editor::Session,format::{Save,Value}};
use sha2::{Digest,Sha256};
use std::collections::HashSet;
fn cycle(s:&Save,id:u32,path:String,ancestors:&mut HashSet<u32>,budget:&mut usize,depth:usize)->Result<Option<serde_json::Value>,String>{
 if *budget==0 ||depth>64{return Err("Bounded ownership audit exhausted".into());}*budget-=1;
 let id=s.follow(id)?;
 if !ancestors.insert(id){return Ok(Some(serde_json::json!({"record":id,"path":path})));}
 let result=if let Value::Map(ids,keys)=s.value(id)? {
  let mut found=None;
  for (index,(child,key)) in ids.iter().zip(keys).enumerate(){
   if let Some(row)=cycle(s,*child,format!("{path}.{}",if key.is_empty(){index.to_string()}else{key.clone()}),ancestors,budget,depth+1)? {found=Some(row);break;}
  }found
 }else{None};
 ancestors.remove(&id);Ok(result)
}
fn main()->Result<(),String>{
 let path:std::path::PathBuf=std::env::args().nth(1).ok_or("Save required")?.into();let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let session=Session::open(path.clone())?;let s=&session.save;
 let mut rows=vec![];
 for club in session.domestic_league()?.clubs.into_iter().filter(|c|[22457,23252,15307,10791,36391,37106].contains(&c.id)){
  for p in club.players{
   let id=s.follow(p.id)?;let Ok(reference)=s.field(id,"to_purchase")else{continue;};let target=s.follow(reference)?;
   if matches!(s.value(target)?,Value::Empty|Value::Number(_)){continue;}
   let mut budget=4096;let found=cycle(s,target,"to_purchase".into(),&mut HashSet::new(),&mut budget,0);
   rows.push(serde_json::json!({"club":club.name,"club_id":club.id,"player":p.name,"player_id":id,"target":target,
    "cycle":found.as_ref().ok().and_then(|x|x.clone()),"error":found.err(),"records_inspected":4096-budget}));
  }
 }
 if bytes!=s.bytes ||bytes!=std::fs::read(&path).map_err(|e|e.to_string())?{return Err("Ownership audit changed source".into());}
 println!("{}",serde_json::json!({"source_sha256":format!("{:x}",Sha256::digest(&bytes)),"rows":rows,"source_unchanged":true}));Ok(())
}
