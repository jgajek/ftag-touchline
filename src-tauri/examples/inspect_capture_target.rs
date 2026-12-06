//! Rebuild capture proposals from a saved failed state without executing games.
use ftag_editor::{simulation::State,native_ai_map::Map,native_ai_capture as capture,
    native_ai_capture_routes as routes,native_ai_plan as plan,native_ai_skill::LocalContext,native_ai_flight};
use std::io::{self,Read};
fn main()->Result<(),String> {
    if !cfg!(feature="native-opposing-occupancy") {return Err("Requires experimental occupancy".into());}
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let value:serde_json::Value=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let state:State=serde_json::from_value(value["evaluation"]["state"].clone()).map_err(|e|e.to_string())?;
    let side=0;
    let map=Map::from_match(&state.scene,&state.contact_context,side)?;
    let c=capture::Context::from_match(&map,&state.contact_context)?.ok_or("No opposing carrier")?;
    let local=LocalContext::from_match(&map,&state.contact_context,state.scene.genius_factor as f32)?;
    let flight=native_ai_flight::Context::from_match(&map,&state.contact_context)?;
    let time=ftag_editor::native_ai::time_info(&state.contact_context,side)?;
    let priority=routes::priorities(&map,&c,None)?;
    let mut rng=state.native_ai_snapshot.as_ref().ok_or("No native AI state")?.generator.clone();
    let mut inspected=0;
    for actor in priority.tackling {
        let routes=routes::process_man(&map,actor,&c,&priority.pressing,0.,time.point_left,&local,&mut rng)?;
        for items in routes.plans {
            inspected+=1;
            let mut board=map.clone();
            let context=plan::Context{points:time.point_left,initial_ball:c.ball_position,focal_player:actor,
                flight:flight.clone(),skill:Some(local.clone()),capture:Some(c)};
            if let Err(error)=plan::evaluate(&mut board,&items,&context) {
                let command=ftag_editor::native_ai_adapter::portable_action(0.,&items)?;
                let moves=board.moves.iter().map(|m|serde_json::json!({"field_id":board.players[m.player].field_id,"move":m})).collect::<Vec<_>>();
                println!("{}",serde_json::json!({"error":error,"inspected":inspected,"focal_field_id":board.players[actor].field_id,
                    "command":command,"projected_moves":moves,"applied":board.applied,"initial_ball":c.ball_position,
                    "target_occupant":board.at(c.ball_position).map(|i|board.players[i].field_id),
                    "private_caches_retained":false,"native_live_observation":false,
                    "scope":"Reconstructed proposal trace from serialized failed state; this does not certify the original private finder chain or a native game crash."}));
                return Ok(());
            }
        }
    }
    Err(format!("No failing reconstructed proposal in {inspected} inspections"))
}
