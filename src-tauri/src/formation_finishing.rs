//! Conditional current-square finishing duties, not delivery plans or win odds.
//! Uses the executor's ordinary-shot kernels and unchanged-board pass links.
use crate::{format::Result,simulation::State,simulation_search,formation_progression,movement};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Serialize)]
pub struct ShotDuty {
 pub action:&'static str,pub route:movement::PrecisionRoute,
 /// Attacker maximum minus the strongest defender maximum. Not a probability.
 pub ceiling_margin:Option<i64>,
 /// Attacker minimum minus the strongest defender maximum. Ties favour shooter.
 pub guarantee_margin:Option<i64>,
}
#[derive(Clone,Serialize)]
pub struct Finisher {
 pub manage_id:usize,pub name:String,pub position:[i32;2],pub class:String,pub giftedness:u8,
 pub energy:f64,pub effective_attributes:[f64;4],pub has_foot_possession:bool,
 pub uncontested_inbound_links:usize,pub possible_inbound_links:usize,
 pub current_carrier_uncontested_hops:Option<usize>,pub current_carrier_possible_hops:Option<usize>,
 pub shots:Vec<ShotDuty>,
}
#[derive(Serialize)]
pub struct Profile {pub side:usize,pub current_carrier:Option<usize>,pub players:Vec<Finisher>,pub inspected_shots:usize}

pub fn analyse(state:&State)->Result<Profile> {
 let side=simulation_search::human_side(state)?;
 let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing finishing identities")?;
 let ids=roster.active.iter().map(|p|(p.field_id,p.manage_id as usize)).collect::<BTreeMap<_,_>>();
 if ids.len()!=roster.active.len() || ids.values().collect::<BTreeSet<_>>().len()!=ids.len() {return Err("Ambiguous finishing identities".into());}
 let precision=movement::precision_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let power=movement::power_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let delivery=formation_progression::analyse_delivery(state,&precision)?;
 let root=if state.contact_context.ball_head || state.contact_context.ball_hand {None}else {
  usize::try_from(state.contact_context.restarts[side].ball_slot).ok().and_then(|slot|roster.active.get(slot)).map(|p|p.field_id)
 };
 let uncontested=root.map(|root|formation_progression::directed_hops(&delivery.routes,root,|p|p.uncontested)).unwrap_or_default();
 let possible=root.map(|root|formation_progression::directed_hops(&delivery.routes,root,|p|p.can_beat_contest_floors)).unwrap_or_default();
 let mut by_player=BTreeMap::<usize,Finisher>::new();let inspected_shots=precision.len()+power.len();
 for (action,routes) in [("precision",precision),("power",power)] {for route in routes {
  let id=*ids.get(&route.actor).ok_or("Missing finishing actor identity")?;
  let player=state.scene.players.iter().find(|p|p.id==route.actor && p.team as usize==side).ok_or("Missing finishing actor")?;
  let entry=by_player.entry(id).or_insert_with(||Finisher{manage_id:id,name:player.name.clone(),position:[player.x,player.y],class:player.class.clone(),giftedness:player.giftedness,
   energy:player.energy,effective_attributes:crate::play_calculator::effective_attributes(player,&state.scene.weather),has_foot_possession:root==Some(player.id),
   uncontested_inbound_links:delivery.routes.iter().filter(|r|r.receiver==player.id && r.uncontested).count(),
   possible_inbound_links:delivery.routes.iter().filter(|r|r.receiver==player.id && r.can_beat_contest_floors).count(),
   current_carrier_uncontested_hops:uncontested.get(&player.id).copied(),current_carrier_possible_hops:possible.get(&player.id).copied(),shots:vec![]});
  // A wall's separate collective contest is not represented by individual
  // blocker envelopes. Withhold the margin instead of treating it as zero.
  let ceiling=route.blockers.iter().map(|d|d.rolls[1]).max().unwrap_or(0) as i64;
  let ceiling_margin=route.wall.is_none().then_some(route.rolls[1] as i64-ceiling);
  let guarantee_margin=route.wall.is_none().then_some(route.rolls[0] as i64-ceiling);
  entry.shots.push(ShotDuty{action,route,ceiling_margin,guarantee_margin});
 }}
 Ok(Profile{side,current_carrier:root.and_then(|id|ids.get(&id).copied()),players:by_player.into_values().collect(),inspected_shots})
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn profiles_are_bounded_name_independent_and_do_not_advance_private_inputs() {
  for raw in [include_str!("../../tests/fixtures/specialist-kickoff.json"),include_str!("../../tests/fixtures/crossing-ready-away-kickoff.json")] {
   let state:State=serde_json::from_str(raw).unwrap();let mut state=crate::preparation_advice::human_perspective(&state).unwrap();
   let frozen=crate::match_checkpoint::state_digest(&state).unwrap();let a=analyse(&state).unwrap();
   assert!(!a.players.is_empty());assert!(a.inspected_shots<=22);
   for p in &a.players {assert_eq!(p.shots.len(),2);assert_eq!(p.shots[0].action,"precision");assert_eq!(p.shots[1].action,"power");}
   assert_eq!(frozen,crate::match_checkpoint::state_digest(&state).unwrap());
   for p in &mut state.scene.players {p.name="Same name".into();}
   let b=analyse(&state).unwrap();
   let keys=|p:&Profile|p.players.iter().map(|f|(f.manage_id,f.position,f.shots.iter().map(|s|(s.action,s.route.potential,s.route.rolls,s.ceiling_margin)).collect::<Vec<_>>())).collect::<Vec<_>>();
   assert_eq!(keys(&a),keys(&b));
  }
 }
}
