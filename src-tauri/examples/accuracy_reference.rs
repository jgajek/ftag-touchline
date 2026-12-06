use ftag_editor::{play_calculator::Scene,draw_forecast::Snapshot,discipline,movement};
fn main()->Result<(),String>{
 let mut shots=vec![];
 for am in [false,true]{for accuracy in 1..=300{for mode in [0,1,3]{for gift in 0..=5{
  if mode!=3&&gift!=0{continue;}
  let scene:Scene=serde_json::from_value(serde_json::json!({"players":[
   {"id":1,"team":0,"x":9,"y":3,"class":if am{"AM"}else{"F"},"name":"Shooter","attributes":[accuracy,1,1,1],"giftedness":gift},
   {"id":101,"team":1,"x":11,"y":3,"class":"GK","name":"Keeper","attributes":[1,1,100,1],"giftedness":0}],
   "actor":1,"ball":1,"target":[11,3],"action":"precision","rng":"normal","weather":"normal"})).map_err(|e|e.to_string())?;
  let mut rng:Snapshot=serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).map_err(|e|e.to_string())?;
  rng.low_random=mode;rng.balanced=false;
  let context=discipline::Captured{use_wait:None,penalty_manager_dispatch:None,manual_changes_allowed:None,turn_state:None,
   campaign_generator:rng.generator.clone(),game:discipline::Context{duration:20.,ball_team_turn:0,..Default::default()},
   players:scene.players.iter().map(|p|(p.id,discipline::Player{id:p.id,team:p.team,position:[p.x,p.y],energy:p.energy as f32,..Default::default()})).collect(),
   restarts:Default::default(),ball_hand:false,ball_head:false,ball_reflect:None,ball_position:[9,3],walls:Default::default(),wall_members:Default::default()};
  let route=movement::precision_routes(&scene,&context,&rng,0)?.remove(0);
  shots.push(serde_json::json!([accuracy,am,mode,gift,route.potential,route.rolls[0],route.rolls[1]]));
 }}}}
 let keepers=(0..=2).flat_map(|tier|(1..=300).map(move|defence|[tier,defence,ftag_editor::roster_flexibility::precision_keeper_reference(defence as f64,tier as u8)])).collect::<Vec<_>>();
 println!("{}",serde_json::json!({"shots":shots,"keepers":keepers}));Ok(())
}
