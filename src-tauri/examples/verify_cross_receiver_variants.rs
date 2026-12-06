//! Research proof that receiver metadata does not select an aerial recipient.
use ftag_editor::{simulation::State,crossing};
use std::io::{self,Read};
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let state:State=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let mut scene=state.scene;
    let actor=scene.players.iter().find(|p|p.id==scene.ball).ok_or("Missing carrier")?;
    let team=actor.team;let actor_id=actor.id;
    let (target,_)=crossing::flank(actor).ok_or("Carrier is not on a crossing flank")?;
    scene.actor=actor_id;scene.action="cross".into();scene.target=target;scene.receiver=None;
    let baseline=crossing::forecast_with_context(&scene,&state.draw_snapshot,Some(&state.contact_context))?;
    let expected=serde_json::to_value(&baseline).map_err(|e|e.to_string())?;
    let recipients:Vec<_>=scene.players.iter().filter(|p|p.team==team && p.id!=actor_id && !p.wall).map(|p|p.id).collect();
    for receiver in &recipients {
        scene.receiver=Some(*receiver);
        let replay=crossing::forecast_with_context(&scene,&state.draw_snapshot,Some(&state.contact_context))?;
        if serde_json::to_value(replay).map_err(|e|e.to_string())?!=expected {
            return Err(format!("Receiver {receiver} changed the crossing replay"));
        }
    }
    println!("{}",serde_json::json!({"variants":recipients.len()+1,"receiver_ids":recipients,
        "all_physics_state_and_rng_exact":true,"outcome":baseline.outcome,"raw":baseline.raw,
        "scope":"One supplied native-context crossing; receiver metadata variants, not alternative physical placements or global action equivalence"}));
    Ok(())
}
