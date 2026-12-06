//! Conditional ordinary foot-pass contests at the current squares.
//! Uses the executor's interception chain and offside check, without rolling,
//! applying energy, moving defenders or claiming a legal possession sequence.
use super::*;
#[derive(Clone,Debug,Serialize)]
pub struct GroundRoute {
 pub actor:u32,pub name:String,pub receiver:u32,pub receiver_name:String,
 pub origin:[i32;2],pub target:[i32;2],pub giftedness:u8,pub potential:u32,pub rolls:[u32;2],
 pub blockers:Vec<ShotBlocker>,pub wall:Option<[i32;2]>,pub offside:bool,
 pub uncontested:bool,pub clears_contest_ceilings:bool,pub can_beat_contest_floors:bool,
 #[serde(skip_serializing_if="Option::is_none")] pub diverted_receiver:Option<PassRecipient>,
}
#[derive(Clone,Debug,Serialize)]
pub struct PassRecipient {pub id:u32,pub name:String,pub team:u8}
pub fn ground_routes(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot,team:u8)->Result<Vec<GroundRoute>> {
 snapshot.validate()?;
 if team>1 || scene.players.iter().any(|p|p.team>1 || p.giftedness>5) {return Err("Invalid passing matchup team or giftedness".into());}
 let mut run=Run {
  plan_failed:false,logic_reset:false,attribute_cache:current_attributes(scene),stop_reaction:false,native_failed:false,
  skill_result:1,offside:false,goal:false,scored_by:None,pending_free_kick:None,pending_penalty:None,pending_changes:None,
  victim_link_id:None,changes:vec![],scene:scene.clone(),rng:snapshot.clone(),context:context.clone(),
  stages:vec![],raw:vec![],campaign_raw:vec![],energy:BTreeMap::new(),ball:Some(scene.ball),ball_pos:context.ball_position,
  last_touch:team,outcome:String::new(),success:true,
 };
 let active=scene.players.iter().enumerate().filter(|(_,p)|p.team==team && !p.wall
  && !context.players.get(&p.id).is_some_and(|n|n.unavailable || n.injured || n.card==2)).map(|(i,_)|i).collect::<Vec<_>>();
 if active.len()>11 {return Err("Passing matchup supports at most eleven active teammates".into());}
 let definitions=ground_pass::rules();
 let range=definitions["pass"]["range"].as_f64().unwrap() as i32;
 let minimum=definitions["pass"]["min_range"].as_f64().unwrap() as i32;
 let mut out=vec![];
 for &a in &active {for &b in &active {
  if a==b {continue;}
  let p=&scene.players[a];let receiver=&scene.players[b];let origin=point(p);let target=point(receiver);
  let distance=(origin[0]-target[0]).abs().max((origin[1]-target[1]).abs());
  if !(minimum..=range).contains(&distance) {continue;}
  run.scene.actor=p.id;run.scene.ball=p.id;run.scene.target=target;run.scene.action="pass".into();
  run.ball=Some(p.id);run.ball_pos=origin;
  let potential=run.potential(a,1,1.);let rolls=ordinary_shot_matchup::support(potential,p.giftedness,snapshot);
  let chain=run.pass_chain(a,false);let mut blockers=vec![];
  for d in chain.defenders {
   if !d.direct && d.defence==0. {continue;}
   let player=&scene.players[d.man];let potential=crate::native_math::round(d.defence*100.).max(1.) as u32;
   blockers.push(ShotBlocker{id:player.id,name:player.name.clone(),giftedness:player.giftedness,potential,
    rolls:ordinary_shot_matchup::support(potential,player.giftedness,snapshot),intercept_at:d.tile,moves:d.moves});
  }
  let mapped=if cfg!(feature="native-opposing-occupancy") {crate::play_calculator::action_map_occupant(scene,target).unwrap_or(b)}else{b};
  let offside=crate::possession::pass_offside(&run.scene,&run.context,a,mapped);
  let diverted_receiver=(mapped!=b).then(||PassRecipient{id:scene.players[mapped].id,name:scene.players[mapped].name.clone(),team:scene.players[mapped].team});
  // A winning roll need not deliver to the intended teammate when an opposing
  // player occupies the same target. Such a link cannot carry this team graph.
  let eligible=!offside && chain.wall.is_none() && diverted_receiver.is_none();
  out.push(GroundRoute{actor:p.id,name:p.name.clone(),receiver:receiver.id,receiver_name:receiver.name.clone(),origin,target,
   giftedness:p.giftedness,potential,rolls,uncontested:eligible && blockers.is_empty(),
   clears_contest_ceilings:eligible && blockers.iter().all(|d|rolls[0]>=d.rolls[1]),
   can_beat_contest_floors:eligible && blockers.iter().all(|d|rolls[1]>=d.rolls[0]),blockers,wall:chain.wall,offside,diverted_receiver});
 }}
 debug_assert!(run.raw.is_empty() && run.campaign_raw.is_empty() && run.stages.is_empty() && run.energy.is_empty());
 Ok(out)
}

#[cfg(test)]
mod tests {
 use super::*;
 use super::super::tests::{player,context,snapshot,known_turn};
 fn fixture()->Scene {
  let mut a=player(1,0,2,3,"MF",1.,1.);a.attributes[1]=60.;
  serde_json::from_value(serde_json::json!({"players":[a,player(2,0,5,3,"FW",1.,1.),
   player(101,1,4,4,"DM",30.,1.),player(102,1,4,2,"DF",20.,1.),player(103,1,11,3,"GK",40.,1.),player(104,1,9,6,"D",1.,1.)],
   "actor":1,"ball":1,"target":[5,3],"action":"pass","rng":"normal","weather":"normal"})).unwrap()
 }
 #[cfg(feature="native-opposing-occupancy")]
 #[test]
 fn opposing_map_recipient_is_not_counted_as_a_friendly_delivery_link() {
  let mut s=fixture();s.players[3].x=5;s.players[3].y=3;
  let r=snapshot(0);let c=context(&s,&r);
  let route=ground_routes(&s,&c,&r,0).unwrap().into_iter().find(|p|p.actor==1 && p.receiver==2).unwrap();
  assert_eq!(route.diverted_receiver.as_ref().unwrap().id,102);
  assert!(!route.uncontested && !route.clears_contest_ceilings && !route.can_beat_contest_floors);
 }
 #[test]
 fn pass_profiles_match_native_contests_and_consume_no_streams() {
  for side in 0..=1 {for weather in ["normal","rain","snow"] {for word in [0,1,0x93a12bc7,u32::MAX] {
   let mut s=fixture();s.weather=weather.into();s.players[0].energy=73.;
   if side==1 {for p in &mut s.players {p.team=1-p.team;p.x=11-p.x;p.y=6-p.y;}s.target=[6,3];}
   let r=snapshot(word);let mut c=context(&s,&r);known_turn(&mut c,3.);
   let untouched=serde_json::to_value((&s,&c,&r)).unwrap();
   let routes=ground_routes(&s,&c,&r,side).unwrap();
   let profile=routes.iter().find(|p|p.actor==1 && p.receiver==2).unwrap();
   assert!(!profile.blockers.is_empty());assert!(!profile.uncontested);assert!(!profile.offside);
   let replay=forecast(&s,&r,&c).unwrap();let mut contests=0;
   for stage in &replay.stages {if let (Some(values),Some(id))=(stage.potentials,stage.opponent) {
    let d=profile.blockers.iter().find(|d|d.id==id).expect("Executor pass interceptor absent from profile");
    assert_eq!(values,[profile.potential,d.potential]);assert_eq!(stage.tile,d.intercept_at);contests+=1;
   }}
   assert!(contests>0);assert_eq!(untouched,serde_json::to_value((&s,&c,&r)).unwrap());
  }}}
 }
 #[test]
 fn forward_offside_is_directional_and_inactive_endpoints_are_excluded() {
  let mut s=fixture();s.players[0].x=7;s.players[1].x=10;
  s.players[2].x=8;s.players[3].x=9;
  let r=snapshot(0);let mut c=context(&s,&r);
  let profiles=ground_routes(&s,&c,&r,0).unwrap();
  let forward=profiles.iter().find(|p|p.actor==1).unwrap();let back=profiles.iter().find(|p|p.actor==2).unwrap();
  assert!(forward.offside && !forward.uncontested && !forward.can_beat_contest_floors && !forward.clears_contest_ceilings);
  assert!(!back.offside);
  for kind in [0,1,2] {
   let n=c.players.get_mut(&2).unwrap();n.unavailable=kind==0;n.injured=kind==1;n.card=if kind==2 {2}else{0};
   assert!(ground_routes(&s,&c,&r,0).unwrap().is_empty());
  }
 }
 #[test]
 fn talent_ceiling_comparison_is_conservative_and_equal_rolls_clear_a_contest() {
  let mut s=fixture();s.players[0].giftedness=5;s.players[0].attributes[1]=100.;
  s.players.remove(3);s.players[2].class="D".into();s.players[2].x=3;s.players[2].y=3;s.players[2].attributes[2]=61.;
  let mut r=snapshot(0);r.low_random=3;let c=context(&s,&r);
  let profile=ground_routes(&s,&c,&r,0).unwrap().into_iter().find(|p|p.actor==1).unwrap();
  assert_eq!(profile.rolls,[60,99]);assert_eq!(profile.blockers[0].rolls,[1,60]);
  assert!(profile.clears_contest_ceilings && profile.can_beat_contest_floors);
  r.low_random=0;let profile=ground_routes(&s,&c,&r,0).unwrap().into_iter().find(|p|p.actor==1).unwrap();
  assert!(!profile.clears_contest_ceilings && profile.can_beat_contest_floors);
 }
 #[test]
 fn dm_two_square_interception_requires_its_native_bonus_zone() {
  let mut s=fixture();s.players.remove(3);s.players[0].x=5;s.players[1].x=8;s.target=[8,3];
  s.players[2].x=7;s.players[2].y=5;
  let r=snapshot(0);let c=context(&s,&r);
  let enabled=ground_routes(&s,&c,&r,0).unwrap().into_iter().find(|p|p.actor==1).unwrap();
  assert!(enabled.blockers.iter().any(|p|p.id==101));
  s.players[2].x=4;
  let disabled=ground_routes(&s,&c,&r,0).unwrap().into_iter().find(|p|p.actor==1).unwrap();
  assert!(!disabled.blockers.iter().any(|p|p.id==101));
 }
}
