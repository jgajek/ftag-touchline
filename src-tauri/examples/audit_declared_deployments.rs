//! Inspect already-declared preparations, without executing a match.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
    simulation_adversarial::Strategy,simulation_search,preparation_advice,match_checkpoint,roster::Value};
use serde::Deserialize;
use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,
    context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Plan {label:String,strategy:Strategy}
#[derive(Deserialize)]struct Probe {actor_manage_id:u32,receiver_manage_id:u32,action:String}
#[derive(Deserialize)]struct Input {source:Source,plans:Vec<Plan>,#[serde(default)] probe:Option<Probe>}
fn get(v:&Value,key:&str)->Option<Value> {
    match v {Value::Object(v)|Value::Table(v)=>v.iter().find(|(k,_)|k==key).map(|(_,v)|v.clone()),_=>None}
}
fn main()->Result<(),String>{
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&v.source.path).map_err(|e|e.to_string())?;
    let session=Session::open(v.source.path.clone())?;
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.source.teams,v.source.seeds,
        save::Preparation::Saved,&v.source.context,None,v.source.human_home)?;
    let state=preparation_advice::human_perspective(&state)?;
    let initial_digest=match_checkpoint::state_digest(&state)?;let mut plans=vec![];
    for p in v.plans {
        let s=simulation_search::deploy(&state,&p.strategy)?;let mut teams=vec![];
        let deployed_digest=match_checkpoint::state_digest(&s)?;
        let kickoff_possession=ftag_editor::formation_matchup::assess_for_advice(&s)?.kickoff_possession;
        let probe=if let Some(probe)=&v.probe {
            let side=simulation_search::human_side(&s)?;
            let r=s.contact_context.restarts[side].roster.as_ref().unwrap();
            let actor=r.active.iter().find(|m|m.manage_id==probe.actor_manage_id).ok_or("Missing probe actor")?;
            let receiver=r.active.iter().find(|m|m.manage_id==probe.receiver_manage_id).ok_or("Missing probe receiver")?;
            let mut scene=s.scene.clone();scene.actor=actor.field_id;scene.action=probe.action.clone();
            scene.receiver=Some(receiver.field_id);scene.target=receiver.position;
            Some(match ftag_editor::movement::forecast(&scene,&s.draw_snapshot,&s.contact_context) {
                Ok(f)=>serde_json::json!({"outcome":f.outcome,"success":f.success,"stages":f.stages,
                    "raw":f.raw,"campaign_raw":f.campaign_raw,"next_index":f.next_index,
                    "owner":f.players.iter().find(|p|Some(p.id)==f.ball_owner).map(|p|&p.name)}),
                Err(error)=>serde_json::json!({"error":error}),
            })
        }else{None};
        if deployed_digest!=match_checkpoint::state_digest(&s)? {return Err("Probe changed deployment".into());}
        for side in 0..2 {
            let r=s.contact_context.restarts[side].roster.as_ref().ok_or("Missing audit squad")?;
            let active=r.active.iter().map(|m|serde_json::json!({"manage_id":m.manage_id,
                "field_id":m.field_id,"link_id":m.link_id,"energy":m.energy,"card":m.card,
                "injured":m.injured,"position":m.position,"name":get(&r.players[m.manage_id as usize],"name")})).collect::<Vec<_>>();
            let players=r.players.iter().enumerate().map(|(i,p)|serde_json::json!({"manage_id":i,
                "fields":(["name","placement","energy","class","class2","trauma","trauma_recover","card"].into_iter()
                    .map(|k|(k,get(p,k))).collect::<std::collections::BTreeMap<_,_>>())})).collect::<Vec<_>>();
            let field=s.scene.players.iter().filter(|p|p.team as usize==side && !p.wall).map(|p|
                serde_json::json!({"id":p.id,"name":p.name,"class":p.class,"at":[p.x,p.y],
                    "energy":p.energy,"attributes":p.attributes})).collect::<Vec<_>>();
            teams.push(serde_json::json!({"club":s.sides[side],"active":active,"field":field,
                "players":players,"replacement":r.replacement,
                "order":r.team_fields.iter().find(|(k,_)|k=="order").map(|(_,v)|v)}));
        }
        plans.push(serde_json::json!({"label":p.label,"deployed_digest":deployed_digest,"probe":probe,
            "kickoff_possession":kickoff_possession,
            "teams":teams,"lineup":simulation_search::current_lineup(&s)?,
            "rngs":(&s.draw_snapshot,&s.contact_context.campaign_generator,
                s.native_ai_snapshot.as_ref().map(|a|&a.generator))}));
    }
    if match_checkpoint::state_digest(&state)?!=initial_digest || session.save.bytes!=bytes
        || std::fs::read(&v.source.path).map_err(|e|e.to_string())?!=bytes {return Err("Audit changed source".into());}
    println!("{}",serde_json::json!({"initial_digest":initial_digest,"plans":plans,"source_unchanged":true}));Ok(())
}
