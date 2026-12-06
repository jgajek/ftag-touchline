//! Isolate the native trace's shared-object move/empty-target consequence.
use ftag_editor::{native_ai_map::{Map,Man,Move},native_ai_capture::{self as capture,Action,Candidate,Origin,Context},roster::Value};
fn man(team:u8,at:[i32;2])->Result<Man,String> {
    let values=Value::Object(vec![("team".into(),Value::Number(team as f64)),
        ("p".into(),Value::Vector(at.map(|x|x as f32).to_vec())),
        ("class".into(),Value::Text("cm".into())),("on".into(),Value::Number(1.)),
        ("param".into(),Value::Object(["prec","pass","atak","cont"].into_iter().map(|k|(k.into(),Value::Number(1.))).collect()))]);
    Ok(Man{field_id:team as u32*100+2,values:values.into()})
}
fn main()->Result<(),String> {
    if !cfg!(feature="native-opposing-occupancy") {return Err("Requires experimental opposing occupancy".into());}
    let mut map=Map::new(vec![man(0,[8,3])?,man(1,[8,3])?],0)?;
    let before=serde_json::to_value(&map).map_err(|e|e.to_string())?;
    let visible=map.at([8,3]).ok_or("Missing initial alias")?;
    assert_eq!(visible,1);
    // update_map_param moves the mapped object and clears its old cell. It
    // does not restore the own player that still occupies the old coordinates.
    map.queue(Move::new(visible,[8,3],[7,3],true))?;map.update()?;
    let values:&Value=&map.players[0].values;
    let Value::Object(fields)=values else {return Err("Expected player object".into());};
    assert_eq!(fields.iter().find(|(k,_)|k=="p").map(|(_,v)|v),Some(&Value::Vector(vec![8.,3.])));
    assert!(map.at([8,3]).is_none());assert_eq!(map.at([7,3]),Some(1));
    let c=Context{ball_carrier:1,ball_position:[8,3],ball_hand:false,capture_gk_used:false,
        enemy_help:false,red_cards:0,enable_skill:false};
    let candidate=Candidate{action:Action::Capture,origin:Origin{p0:[7,3],p1:[8,3],offset:false},chance:1.,bonus:0.,free:0.};
    let error=capture::trace(&mut map,candidate,0,0.,&c,None).unwrap_err();
    assert_eq!(error,"Missing native capture displacement target");
    map.revert(None)?;
    assert_eq!(serde_json::to_value(&map).map_err(|e|e.to_string())?,before);
    println!("{}",serde_json::json!({"source_case":"Move the later opposing map object off a shared square, then trace a capture back to the now-empty cell.",
        "mapped_actor":102,"unmapped_own_player_still_at_target":2,"failure":error,"exact_undo":true,
        "native_live_observation":false,"actual_failed_match_trace_chain_proven":false}));
    Ok(())
}
