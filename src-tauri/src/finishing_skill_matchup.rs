//! Conditional direct finishing skill against the actual goalkeeper. Current
//! positions/energy/modifiers are retained; delivery and future access unproved.
use super::*;
#[derive(Clone,Debug,Serialize)]
pub struct FinishingSkillMatchup {
 pub actor:u32,pub name:String,pub origin:[i32;2],pub action:&'static str,
 pub keeper:u32,pub keeper_name:String,pub keeper_position:[i32;2],pub counter:&'static str,
 pub budget:special_skills::SkillBudget,pub potentials:[u32;2],pub rolls:[[u32;2];2],
 pub geometry_available:bool,pub keeper_on_goal:bool,
}
pub fn finishing_skill_matchups(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot,team:u8)->Result<Vec<FinishingSkillMatchup>> {
 snapshot.validate()?;if team>1 || scene.players.iter().any(|p|p.team>1 || p.giftedness>5)
  || (0..2).any(|side|scene.players.iter().filter(|p|p.team==side).count()>11) {return Err("Invalid finishing-skill team, talent or squad size".into());}
 let keepers=scene.players.iter().enumerate().filter(|(_,p)|p.team!=team && context.players.get(&p.id).and_then(|n|n.role.as_deref()).map_or_else(||p.is_goalkeeper(),|r|r=="gk")).collect::<Vec<_>>();
 if keepers.len()!=1 {return Err("Finishing skill needs one opposing goalkeeper".into());}
 let (d,keeper)=keepers[0];let mut run=ordinary_shot_matchup::inspection_run(scene,context,snapshot);let mut out=vec![];
 for (a,p) in scene.players.iter().enumerate() {
  if p.team!=team || p.wall || p.is_goalkeeper() || context.players.get(&p.id).is_some_and(|n|n.unavailable || n.injured || n.card==2) {continue;}
  for (action,ability,counter) in [("feint","skill_avoid_trick","skill_reaction"),("cannon","skill_cannon_kick","skill_strong_gk")] {
   if p.abilities.get(ability).copied().unwrap_or(0)==0 {continue;}
   run.scene.actor=p.id;run.scene.ball=p.id;run.scene.action=action.into();run.scene.target=point(keeper);run.ball=Some(p.id);run.ball_pos=point(p);
   let budget=run.skill_budget(a,d,ability,Some(counter),0);let potentials=run.skill_potentials(a,d,&mut BTreeSet::new());
   // Geometry only: avoid manual-board occupancy guards and probability tables.
   // Possession, restart/turn ownership and future access are not proved.
   let geometry_available=ball_skills::reason(&run.scene,p).is_none();
   out.push(FinishingSkillMatchup{actor:p.id,name:p.name.clone(),origin:point(p),action,keeper:keeper.id,keeper_name:keeper.name.clone(),keeper_position:point(keeper),counter,budget,potentials,
    rolls:[ordinary_shot_matchup::support(potentials[0],p.giftedness,snapshot),ordinary_shot_matchup::support(potentials[1],keeper.giftedness,snapshot)],
    geometry_available,keeper_on_goal:point(keeper)==[if team==0 {11}else{0},3]});
  }
 }
 debug_assert!(run.raw.is_empty() && run.campaign_raw.is_empty());Ok(out)
}

#[cfg(test)]
mod tests {
 use super::*;
 use super::super::tests::{player,context,snapshot};
 #[test]
 fn conditional_skill_profiles_match_executed_contests_and_overrides_without_drawing() {
  for team in [0,1] {for (action,ability,counter,x) in [("feint","skill_avoid_trick","skill_reaction",10),("cannon","skill_cannon_kick","skill_strong_gk",9)] {
   for level in 1..=3 {for defensive in 0..=3 {for luck in -2..=2 {for word in [0,u32::MAX] {
    let mut a=player(1,0,x,3,"F",20.,20.);a.giftedness=3;a.abilities.insert(ability.into(),level);
    let mut d=player(101,1,11,3,"GK",20.,20.);d.giftedness=4;d.abilities.insert(counter.into(),defensive);
    let mut scene:Scene=serde_json::from_value(serde_json::json!({"players":[a,d],"actor":1,"ball":1,"target":[11,3],"action":action,"rng":"normal","weather":"normal"})).unwrap();
    if team==1 {for p in &mut scene.players {p.team=1-p.team;p.x=11-p.x;p.y=6-p.y;}scene.target=[0,3];}
    let rng=snapshot(word);let mut captured=context(&scene,&rng);
    let native=captured.players.get_mut(&101).unwrap();native.luck_bonus=luck.max(0);native.weak_skill=(-luck).max(0);
    let frozen=serde_json::to_vec(&(&scene,&captured,&rng)).unwrap();
    let profiles=finishing_skill_matchups(&scene,&captured,&rng,team).unwrap();assert_eq!(profiles.len(),1);
    let p=&profiles[0];assert!(p.geometry_available && p.keeper_on_goal);
    assert_eq!(p.budget.attempts,(level as u32).saturating_sub(defensive as u32));
    assert_eq!(frozen,serde_json::to_vec(&(&scene,&captured,&rng)).unwrap());
    let replay=forecast(&scene,&rng,&captured).unwrap();
    let duels=replay.stages.iter().filter(|s|s.actor==1 && s.opponent==Some(101) && s.potentials.is_some()).collect::<Vec<_>>();
    if p.budget.gate==special_skills::SkillGate::Contest {
     assert!(!duels.is_empty() && duels.len()<=p.budget.attempts as usize);
     for duel in duels {assert_eq!(duel.potentials,Some(p.potentials));let rolls=duel.rolls.unwrap();for i in 0..2 {assert!((p.rolls[i][0]..=p.rolls[i][1]).contains(&rolls[i]));}}
    }else {
     assert!(duels.is_empty());assert_eq!(replay.success,p.budget.gate==special_skills::SkillGate::WeaknessSuccess);
    }
   }}}}
  }}
 }
 #[test]
 fn a_counter_budget_does_not_prove_access_and_missing_keeper_is_explicit() {
  let mut a=player(1,0,5,3,"F",20.,20.);a.abilities.insert("skill_avoid_trick".into(),3);
  let d=player(101,1,11,3,"GK",20.,20.);
  let mut scene:Scene=serde_json::from_value(serde_json::json!({"players":[a,d],"actor":1,"ball":1,"target":[11,3],"action":"feint","rng":"normal","weather":"normal"})).unwrap();
  let rng=snapshot(0);let captured=context(&scene,&rng);let profile=finishing_skill_matchups(&scene,&captured,&rng,0).unwrap();
  assert!(!profile[0].geometry_available);assert_eq!(profile[0].budget.gate,special_skills::SkillGate::Contest);
  scene.players.retain(|p|p.id!=101);assert!(finishing_skill_matchups(&scene,&captured,&rng,0).is_err());
 }
}
