//! Structural legality diagnosis only. Deserialized state is not a private replay checkpoint.
use ftag_editor::{simulation::State, play_calculator, movement};
use std::{collections::BTreeMap, io::{self, Read}};
fn main() -> Result<(), String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let s:State=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let actor=s.scene.ball;
    let mut counts=BTreeMap::<String,usize>::new();
    let mut accepted=vec![];
    for action in ["pass","lofted","layoff","longpass","hold","dribble","flankrun","breakin"] {
        for x in 0..12 {for y in 0..7 {
            let mut c=s.scene.clone();c.actor=actor;c.action=action.into();c.target=[x,y];c.receiver=None;
            if action=="layoff" {c.receiver=c.players.iter().find(|p|p.team==0 && p.id!=actor && [p.x,p.y]==[x,y]).map(|p|p.id);}
            let result=match play_calculator::calculate(&c) {
                Err(e)=>format!("schema: {e}"),
                Ok(a) if !a.legal=>format!("illegal: {}",a.reason),
                Ok(_)=>match movement::forecast(&c,&s.draw_snapshot,&s.contact_context) {
                    Err(e)=>format!("forecast: {e}"),
                    Ok(_)=>{accepted.push(serde_json::json!({"action":action,"target":[x,y]}));"accepted".into()}
                }
            };
            *counts.entry(result).or_default()+=1;
        }}
    }
    println!("{}",serde_json::json!({"scope":"structural legality only; no RNG or outcome parity claim", "opposing_occupancy_enabled":cfg!(feature="native-opposing-occupancy"),"reasons":counts,"accepted":accepted}));Ok(())
}
