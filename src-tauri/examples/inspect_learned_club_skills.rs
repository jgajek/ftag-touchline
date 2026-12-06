//! Read-only saved learned skills, excluding class passives and pending markers.
use ftag_editor::editor::Session;
use sha2::{Digest,Sha256};
fn main()->Result<(),String> {
 let path:std::path::PathBuf=std::env::args().nth(1).ok_or("Save path required")?.into();
 let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;let session=Session::open(path.clone())?;
 let league=session.domestic_league()?;let mut clubs=vec![];
 for c in league.clubs {
  let mut players=vec![];let mut errors=vec![];let mut parsed=0;
  for p in c.players {
   match session.player(p.id) {
    Ok(p)=>{parsed+=1;if p.skills.iter().any(|s|!s.id.is_empty() && s.level>0.) {
     players.push(serde_json::json!({"id":p.id,"name":p.name,"energy":p.energy,"class":p.class,"class_star":p.class_star,"classes":p.secondary_classes,"attributes":p.attributes,"giftedness":p.giftedness,"skills":p.skills}));
    }},Err(e)=>errors.push(serde_json::json!({"id":p.id,"name":p.name,"error":e})),
   }
  }
  clubs.push(serde_json::json!({"id":c.id,"name":c.name,"division":c.level,"parsed_players":parsed,"recognized_learned_players":players,"player_errors":errors}));
 }
 if bytes!=session.save.bytes || bytes!=std::fs::read(&path).map_err(|e|e.to_string())? {return Err("Learned skill inventory changed source".into());}
 println!("{}",serde_json::json!({"path":path,"source_sha256":format!("{:x}",Sha256::digest(&bytes)),"profile_team":league.human_team,"country":league.country,"clubs":clubs,"source_unchanged":true}));Ok(())
}
