//! Read-only interval advice. All restart forecasts use isolated state.
use crate::{discipline::Captured,draw_forecast::Snapshot,format::Result,play_calculator::Scene,
    roster::Value,substitution_decisions::{self,Choice},manager_motivation::{HumanFacts,HumanOption}};
use serde::Serialize;
#[derive(Clone,Serialize)]
pub struct Change {pub choice:Choice,pub outgoing_name:String,pub incoming_name:String,
    pub outgoing_energy:f32,pub incoming_energy:f32,pub reason:String}
#[derive(Serialize)]
pub struct FatigueAssessment {pub name:String,pub energy:f32,pub reason:String}
#[derive(Serialize)]
pub struct Advice {
 #[serde(skip_serializing_if="Option::is_none")]pub opening:Option<OpeningReview>,pub substitutions:Vec<Change>,pub changes_left:u32,pub manager_options:Vec<HumanOption>,
    pub manager_note:String,pub warnings:Vec<String>,#[serde(skip_serializing_if="Vec::is_empty")]pub fatigue:Vec<FatigueAssessment>}
pub fn is_halftime(c:&Captured)->bool {c.turn_state.as_ref().is_some_and(|t|t.period==1&&t.terminated)}
pub fn evaluate(scene:&Scene,c:&Captured,draws:&Snapshot,facts:Option<&HumanFacts>)->Result<Advice>{
 evaluate_for(scene,c,draws,facts,crate::turn_search::Priority::Balanced)
}
pub fn evaluate_for(scene:&Scene,c:&Captured,draws:&Snapshot,facts:Option<&HumanFacts>,priority:crate::turn_search::Priority)->Result<Advice>{
 if !is_halftime(c){return Err("Halftime advice requires a completed first half".into());}
 let teams=draws.human.iter().enumerate().filter(|(_,h)|**h).map(|(i,_)|i).collect::<Vec<_>>();
 let [team]=teams.as_slice() else{return Err("Halftime advice requires one human team".into());};let team=*team;
 let mut roster=c.restarts[team].roster.clone().ok_or("Missing halftime squad")?;
 if !roster.human||!roster.local{return Err("Missing local human halftime squad".into());}
 // Summary recovery is already reflected in the captured runtime. Save its
 // current energy into the cloned campaign players, without recovering twice.
 roster.save_team(false)?;
 let changes_left=roster.replacement.required("change_left")?.number()?.max(0.) as u32;
 let params=crate::formation::ScoreParameters{match_id:roster.match_id.clone().ok_or("Missing halftime competition")?,..Default::default()};
 let mut scores=Vec::new();
 for p in &roster.players {
  let mut isolated=draws.generator.clone();
  let energy=p.required("energy")?.number()?;
  let score=crate::formation::evaluate(p,&params,crate::formation::ScoreOptions{ban:true,..Default::default()},None,&mut isolated,&mut vec![])?.score;
  // Native formation scores are normalized by 100. Compare in role-score
  // points so the two-point improvement threshold and energy weight agree.
  scores.push(score.map(|v|100.*v*(energy/50.).clamp(0.,1.)));
 }
 let mut substitutions=Vec::new();
 let development=priority==crate::turn_search::Priority::PlayerDevelopment;
 let conserving=priority==crate::turn_search::Priority::Energy;
 let weights=if development {crate::turn_search::development_weights(c,team)}else{vec![]};
 // The tactical HUD disables changes when the period has zero actions left.
 // The separate interval Substitute button uses roster eligibility instead.
 {
  for _ in 0..changes_left.min(11){
   let mut best:Option<(f32,Change)>=None;
   for outgoing in 0..roster.players.len(){for incoming in 0..roster.players.len(){
    if !roster.can_manual_substitute(outgoing,incoming)?{continue;}
    let out=&roster.players[outgoing];let new=&roster.players[incoming];
    let role=crate::formation_placement::position(out.placement()?,0.)?.role;
    let q=scores[outgoing][role];let n=scores[incoming][role];
    let old_energy=out.required("energy")?.number()?;let energy=new.required("energy")?.number()?;
    let injured=out.member("trauma").is_some_and(Value::truthy);
    // Keep the current tactical role; a forward's finishing score alone is
    // not a reason to remove a midfielder who supplies passes from the front.
    if !injured&&new.basic_class()?!=out.basic_class()?{continue;}
    let gain=energy-old_energy;
    let rest=old_energy<=60.&&gain>=15.&&n>=q*if conserving {0.5}else{0.85}
        && (!conserving||new.basic_class()?==out.basic_class()?);
    let reason=if injured {"Replace an injured player".to_string()}
     else if n>q*1.1 && n-q>2. {"Stronger role coverage at current energy".into()}
     else if rest {if conserving {"Rest a tired player; accepts weaker role coverage to conserve energy".into()}else{"Rest a tired player while retaining role coverage".into()}}
     else if development && weights[incoming]>weights[outgoing]+0.25 && n>=q*0.65 && energy>=old_energy-10.
        && new.basic_class()?==out.basic_class()? {"Give a younger or underused player second-half development time while retaining usable role coverage".into()}
     else{continue;};
    let rank=if injured {1_000_000.+n}else{(n-q)+gain.max(0.)*0.15+if conserving&&rest {1000.}else{0.}+if development {(weights[incoming]-weights[outgoing]) as f32*10.}else{0.}};
    if best.as_ref().is_none_or(|(v,_)|rank>*v){best=Some((rank,Change{choice:Choice{team:team as u8,outgoing,incoming},
     outgoing_name:substitution_decisions::name(c,scene,team,outgoing),incoming_name:substitution_decisions::name(c,scene,team,incoming),
     outgoing_energy:old_energy,incoming_energy:energy,reason}));}
   }}
   let Some((_,choice))=best else{break;};
   roster.stage_manual_substitution(choice.choice.outgoing,choice.choice.incoming)?;
   substitutions.push(choice);
  }
 }
 let mut fatigue=Vec::new();
 for (id,p) in roster.players.iter().enumerate(){
  if p.placement()?[1]<0.||p.member("replace").is_some(){continue;}
  let energy=p.required("energy")?.number()?;if energy>60.{continue;}
  let role=crate::formation_placement::position(p.placement()?,0.)?.role;
  let mut best:Option<(usize,f32)>=None;
  for incoming in 0..roster.players.len(){
   if !roster.can_manual_substitute(id,incoming)?{continue;}
   let reserve=&roster.players[incoming];
   if reserve.required("energy")?.number()?-energy<15.||reserve.basic_class()?!=p.basic_class()?{continue;}
   let quality=scores[incoming][role];
   if best.is_none_or(|(_,q)|quality>q){best=Some((incoming,quality));}
  }
  let reason=if let Some((incoming,quality))=best{
   let reserve=&roster.players[incoming];
   format!("Keep for now under this priority. {} has {:.0} energy but only {:.0}% of the current role score.{}",
    substitution_decisions::name(c,scene,team,incoming),reserve.required("energy")?.number()?,
    if scores[id][role]>0.{quality/scores[id][role]*100.}else{0.},
    if !conserving {" Choose Conserve energy priority to give rest more weight."}else{" The quality loss is too large even for Conserve energy priority."})
  }else if roster.replacement.required("change_left")?.number()?<=0.{"No substitutions remain.".into()}
   else{"No legal reserve in this basic role offers at least 15 more energy. A formation change may be needed to rest this player.".into()};
  fatigue.push(FatigueAssessment{name:substitution_decisions::name(c,scene,team,id),energy,reason});
 }
 let manager_options=facts.map(crate::manager_motivation::human_options).transpose()?.unwrap_or_default();
 let manager_note=if facts.is_none(){"Manager ability availability could not be read. Check Motivation in the game."}
  else if facts.is_some_and(|f|f.already_applied){"Keep the already selected talk; do not pay for it again."}
  else if manager_options.iter().any(|o|o.unavailable.is_none()){"Choose an available talk below, or keep your fame. Effects are described separately; these options are not ranked by predicted second-half outcome."}
  else{"No unlocked, affordable halftime talk is available. Continue without buying a talk."}.into();
 Ok(Advice{opening:None,substitutions,changes_left,manager_options,manager_note,fatigue,warnings:vec![
  "Substitutions use native role scores, current energy and legal bench/quota limits. This is a roster assessment, not a simulated second-half score prediction. Apply changes in the game, refresh, then start the second half.".into()]})
}
#[derive(Serialize)]
pub struct OpeningReview {
 pub baseline:Option<crate::opening_forecast::Forecast>,
 pub selected:Option<crate::opening_forecast::Forecast>,pub compared:usize,pub note:String,
}
pub fn evaluate_with_opening(scene:&Scene,c:&Captured,draws:&Snapshot,facts:Option<&HumanFacts>,priority:crate::turn_search::Priority,ai:Option<&crate::native_ai::Snapshot>)->Result<Advice>{
 let advice=evaluate_for(scene,c,draws,facts,priority)?;
 match add_opening(advice,scene,c,draws,facts,priority,ai){
  Ok(advice)=>Ok(advice),
  Err(error)=>{let mut advice=evaluate_for(scene,c,draws,facts,priority)?;
   advice.warnings.push(format!("Opening forecast unavailable: {error}. Substitution advice remains available."));Ok(advice)}
 }
}
fn add_opening(mut advice:Advice,scene:&Scene,c:&Captured,draws:&Snapshot,facts:Option<&HumanFacts>,priority:crate::turn_search::Priority,ai:Option<&crate::native_ai::Snapshot>)->Result<Advice>{
 let team=draws.human.iter().position(|h|*h).ok_or("Missing human halftime team")?;
 let state=crate::simulation::State{scene:scene.clone(),contact_context:c.clone(),draw_snapshot:draws.clone(),
  zero_time_passes:0,sides:if team==0 {[0,1]}else{[1,0]},native_ai_snapshot:ai.cloned(),manager_motivation:None,cup:None};
 let mut rules=crate::simulation::Rules::default();rules.policies[0].priority=priority;
 rules.policies[0].beam_width=4;rules.policies[0].replay_budget=240;
 if ai.is_none(){advice.opening=Some(OpeningReview{baseline:None,selected:None,compared:0,note:"Opening forecast unavailable: native AI was not captured. Refresh the game before relying on an opening outcome.".into()});return Ok(advice);}
 let mut cache:std::collections::BTreeMap<Vec<(usize,usize)>,Result<crate::opening_forecast::Forecast>>=std::collections::BTreeMap::new();
 let mut trial=|changes:&[Change]|->Result<crate::opening_forecast::Forecast>{
  let key=changes.iter().map(|c|(c.choice.outgoing,c.choice.incoming)).collect::<Vec<_>>();
  if let Some(value)=cache.get(&key){return value.clone();}
  let result=(||{
  let mut staged=state.clone();
  if !changes.is_empty(){
   staged.contact_context.synchronize_roster(&staged.scene)?;
   let roster=staged.contact_context.restarts[team].roster.as_mut().ok_or("Missing halftime squad")?;
   roster.save_team(false)?;
   for change in changes {roster.stage_manual_substitution(change.choice.outgoing,change.choice.incoming)?;}
   roster.confirm_manual_substitutions(0.5)?;
  }
  let restarted=crate::simulation::start_second_half(&staged,&rules)?;
  crate::opening_forecast::evaluate(&restarted,&rules)
  })();cache.insert(key,result.clone());result
 };
 let baseline=trial(&[]);
 let mut candidates=vec![advice.substitutions.clone()];
 for change in &advice.substitutions {if advice.substitutions.len()>1 {candidates.push(vec![change.clone()]);}}
 // Include other legal role-preserving bench options, ordered by native quality
 // and freshness. This is a bounded shortlist, not an exhaustive XI search.
 let mut roster=c.restarts[team].roster.clone().ok_or("Missing halftime squad")?;roster.save_team(false)?;
 let params=crate::formation::ScoreParameters{match_id:roster.match_id.clone().ok_or("Missing halftime competition")?,..Default::default()};
 let mut scores=Vec::new();
 for player in &roster.players {
  let mut rng=draws.generator.clone();let energy=player.required("energy")?.number()?;
  scores.push(crate::formation::evaluate(player,&params,crate::formation::ScoreOptions{ban:true,..Default::default()},None,&mut rng,&mut vec![])?.score.map(|v|100.*v*(energy/50.).clamp(0.,1.)));
 }
 let mut extra=vec![];
 for out in 0..roster.players.len(){for inc in 0..roster.players.len(){
  if !roster.can_manual_substitute(out,inc)?{continue;}
  let a=&roster.players[out];let b=&roster.players[inc];
  if a.basic_class()?!=b.basic_class()?{continue;}
  let energy=b.required("energy")?.number()?;let old=a.required("energy")?.number()?;
  let role=crate::formation_placement::position(a.placement()?,0.)?.role;
  let quality=scores[inc][role];
  let floor=if priority==crate::turn_search::Priority::Energy {0.5}else{0.65};
  if quality<scores[out][role]*floor {continue;}
  extra.push((quality+energy*0.15,Change{choice:Choice{team:team as u8,outgoing:out,incoming:inc},
   outgoing_name:substitution_decisions::name(c,scene,team,out),incoming_name:substitution_decisions::name(c,scene,team,inc),
   outgoing_energy:old,incoming_energy:energy,reason:"Improves the predicted second-half opening".into()}));
 }}
 extra.sort_by(|a,b|b.0.total_cmp(&a.0));
 for (_,change) in extra.into_iter().take(4){candidates.push(vec![change]);}
 // Completed opening outcomes include the human squad's added injury cost.
 let rank=|f:&crate::opening_forecast::Forecast|->Option<f64>{f.complete.then_some((f.goals[0]-f.goals[1]) as f64*1000.-f.injury_cost)};
 let mut selected=if advice.substitutions.is_empty(){baseline.clone().ok()}else{trial(&advice.substitutions).ok()};
 let mut best=selected.as_ref().and_then(rank);
 if let Some(value)=baseline.as_ref().ok().and_then(rank){
  if best.is_some_and(|v|value>v){best=Some(value);advice.substitutions.clear();selected=baseline.clone().ok();advice.fatigue=evaluate_for(scene,c,draws,facts,priority)?.fatigue;}
 }
 for changes in candidates.into_iter().take(8){
  if changes.is_empty(){continue;}
  if let Ok(f)=trial(&changes){if let Some(value)=rank(&f){if best.is_some_and(|v|value>v){
   best=Some(value);advice.fatigue.retain(|p|!changes.iter().any(|ch|ch.outgoing_name==p.name));advice.substitutions=changes;selected=Some(f);
  }}}
 }
 drop(trial);let compared=cache.len();
 let note=match &baseline {Err(e)=>format!("Opening forecast unavailable: {e}. No safe outcome is assumed."),Ok(_)=>
  "Your opening turn and AI reply, or the AI kickoff until your turn. Assumes this formation and no further manager talk. Refresh after any changes.".into()};
 advice.opening=Some(OpeningReview{baseline:baseline.ok(),selected,compared,note});
 advice.warnings=vec!["Apply the recommended changes in the game and refresh before starting the second half. Opening forecasts stop at the next setup decision; they are not full-half predictions.".into()];
 Ok(advice)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn loose_ball_at_halftime_keeps_substitutions_without_an_active_turn(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/halftime-opening-before.json")).unwrap();
  let mut state:crate::simulation::State=serde_json::from_value(v.clone()).unwrap();
  let packet:crate::match_execution::Snapshot=serde_json::from_value(v["execution_snapshot"].clone()).unwrap();
  state.contact_context=packet.restore(&state.contact_context).unwrap();
  let c=&mut state.contact_context;
  for r in &mut c.restarts {r.ball_slot=-1;r.turns_remaining=0.;}
  c.ball_position=[5,3];c.game.ball_team_turn=-1;
  assert!(is_halftime(c));assert!(c.retained_ball_owner().is_none());
  assert!(crate::play_calculator::loose_ball_actor(&state.scene.players,c).is_err());
  let actor=crate::play_calculator::halftime_actor(&state.scene.players,c).unwrap();
  state.scene.actor=actor;state.scene.ball=actor;
  let before=serde_json::to_value((&state.scene,&state.contact_context,&state.draw_snapshot)).unwrap();
  let advice=evaluate_with_opening(&state.scene,&state.contact_context,&state.draw_snapshot,None,
      crate::turn_search::Priority::Energy,state.native_ai_snapshot.as_ref()).unwrap();
  assert!(advice.substitutions.iter().any(|c|c.outgoing_name=="Wojtyra"));
  assert_eq!(serde_json::to_value((&state.scene,&state.contact_context,&state.draw_snapshot)).unwrap(),before);
  state.contact_context.turn_state.as_mut().unwrap().terminated=false;
  assert!(crate::play_calculator::halftime_actor(&state.scene.players,&state.contact_context).is_err());
 }
 #[test]
 fn tired_forward_tradeoff_is_visible_and_energy_priority_can_rest_him(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/wojtyra-halftime-before.json")).unwrap();
  let s:Scene=serde_json::from_value(v["scene"].clone()).unwrap();let c:Captured=serde_json::from_value(v["contact_context"].clone()).unwrap();
  let d:Snapshot=serde_json::from_value(v["draw_snapshot"].clone()).unwrap();let before=serde_json::to_vec(&(&s,&c,&d)).unwrap();
  let balanced=evaluate_for(&s,&c,&d,None,crate::turn_search::Priority::Balanced).unwrap();
  assert!(balanced.substitutions.is_empty(),"preserve the existing passing support as well as the tired forward");
  let tired=balanced.fatigue.iter().find(|p|p.name=="Wojtyra").unwrap();assert_eq!(tired.energy,48.);assert!(!tired.reason.is_empty());
  let rested=evaluate_for(&s,&c,&d,None,crate::turn_search::Priority::Energy).unwrap();
  let ch=rested.substitutions.iter().find(|p|p.outgoing_name=="Wojtyra").unwrap();
  assert_eq!(ch.incoming_name,"Andrzejczak");assert_eq!(ch.outgoing_energy,48.);assert_eq!(ch.incoming_energy,100.);
  assert!(ch.reason.contains("weaker role coverage"));assert!(!rested.fatigue.iter().any(|p|p.name=="Wojtyra"));
  assert_eq!(serde_json::to_vec(&(&s,&c,&d)).unwrap(),before);
  let mut improved=c.clone();improved.restarts[0].roster.as_mut().unwrap().players[15].put("param",Value::Vector(vec![40.,2.,11.,8.])).unwrap();
  let upgrade=evaluate(&s,&improved,&d,None).unwrap();
  assert!(upgrade.substitutions.iter().any(|p|p.incoming_name=="Andrzejczak"&&p.reason.contains("Stronger role coverage")));
 }
 #[test]
 fn captured_interval_is_read_only_and_respects_the_remaining_bench(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/live-halftime-advisor.json")).unwrap();
  let s:Scene=serde_json::from_value(v["scene"].clone()).unwrap();let c:Captured=serde_json::from_value(v["contact_context"].clone()).unwrap();
  let d:Snapshot=serde_json::from_value(v["draw_snapshot"].clone()).unwrap();let before=serde_json::to_vec(&(&s,&c,&d)).unwrap();
  let a=evaluate(&s,&c,&d,None).unwrap();assert!(a.substitutions.len()<=a.changes_left as usize);
  let human=d.human.iter().position(|h|*h).unwrap();let mut r=c.restarts[human].roster.clone().unwrap();r.save_team(false).unwrap();
  for ch in &a.substitutions{assert_eq!(ch.choice.team as usize,human);assert!(r.can_manual_substitute(ch.choice.outgoing,ch.choice.incoming).unwrap());r.stage_manual_substitution(ch.choice.outgoing,ch.choice.incoming).unwrap();}
  assert_eq!(serde_json::to_vec(&(&s,&c,&d)).unwrap(),before);
  let mut full=c.clone();full.turn_state.as_mut().unwrap().period=2;assert!(!is_halftime(&full));assert!(evaluate(&s,&full,&d,None).is_err());
  let mut active=c.clone();active.turn_state.as_mut().unwrap().terminated=false;assert!(!is_halftime(&active));
 }
 #[test]
 fn clear_bench_upgrade_is_available_even_with_the_tactical_hud_disabled(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/live-halftime-advisor.json")).unwrap();
  let s:Scene=serde_json::from_value(v["scene"].clone()).unwrap();let mut c:Captured=serde_json::from_value(v["contact_context"].clone()).unwrap();
  let d:Snapshot=serde_json::from_value(v["draw_snapshot"].clone()).unwrap();let team=d.human.iter().position(|h|*h).unwrap();
  assert_eq!(c.manual_changes_allowed,Some(false));
  let r=c.restarts[team].roster.as_mut().unwrap();
  let pair=(0..r.players.len()).flat_map(|a|(0..r.players.len()).map(move|b|(a,b)))
   .find(|&(a,b)|r.can_manual_substitute(a,b).unwrap()&&r.players[a].basic_class().unwrap()==r.players[b].basic_class().unwrap()).unwrap();
  r.players[pair.1].put("param",Value::Vector(vec![1000.;4])).unwrap();
  r.players[pair.1].put("energy",Value::Number(100.)).unwrap();
  let a=evaluate(&s,&c,&d,None).unwrap();assert!(a.substitutions.iter().any(|x|x.choice.incoming==pair.1));
  c.restarts[team].roster.as_mut().unwrap().replacement.put("change_left",Value::Number(0.)).unwrap();
  assert!(evaluate(&s,&c,&d,None).unwrap().substitutions.is_empty());
 }
}
