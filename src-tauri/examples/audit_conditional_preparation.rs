//! Read-only measurement of the actual raw preparation chase and its shared prefix.
use ftag_editor::{editor::Session,simulation::{self,State,Rules,Report},simulation_save as save,
 simulation_context::MatchContext,preparation_advice,simulation_search,simulation_adversarial::Strategy,
 simulation_metrics::{MetricBasis,TeamMetrics},match_checkpoint,turn_search::{Options,Priority}};
use serde::{Deserialize,Serialize};use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,expected_initial:String}
#[derive(Serialize)]struct Summary {complete:bool,score:[f32;2],metrics:[TeamMetrics;2],decisions:usize,replays:usize,private_final:String}
fn summary(r:&Report)->Result<Summary,String>{Ok(Summary{complete:r.complete,score:r.score,metrics:r.metrics.clone(),decisions:r.decisions,replays:r.replays,private_final:match_checkpoint::state_digest(&r.state)?})}
fn events(v:&[simulation::Event])->Result<Vec<u8>,String>{serde_json::to_vec(&(v,v.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).map_err(|e|e.to_string())}
#[derive(Serialize)]struct PrefixAudit {events:usize,human_decisions:usize,cut_minute:f32,source_prefix_replays:usize,target_prefix_replays:usize,
 source_private_cut:String,target_private_cut:String,full_prefix_events_exact:bool,stopped_prefix_events_exact:bool,
 prefix_metrics_exact:bool,remaining_target_replays:usize,reconstructed_reported_replays:usize,
 resumed_events_exact:bool,resumed_private_final_exact:bool,resumed_metrics_exact:bool,
 public_opportunity_flags_exact:bool,production_reuse_implemented:bool}
#[derive(Serialize)]struct Pair {parent_strategy:Strategy,target_strategy:Strategy,actual_trial_utility:f64,replayed_trial_utility:f64,
 parent:Summary,target:Summary,prefix:PrefixAudit}
#[derive(Serialize)]struct Output {raw_advice:preparation_advice::Advice,pair:Option<Pair>,source_unchanged:bool}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let source=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&source,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 if frozen!=i.expected_initial || initial.cup.is_some(){return Err("Raw audit requires the declared league kickoff".into());}
 // This is the same entry used before Follow refinement, in a cold process.
 let advice=preparation_advice::advise_with_health_candidate(&initial,Priority::Balanced)?;
 let actual=advice.chase.as_ref().and_then(|r|r.trials.iter().find(|t|t.attempted && t.complete && t.utility.is_some()));
 let pair=if let Some(trial)=actual {
  let target=trial.strategy.clone();let rule=target.policy.conditional_search.ok_or("Actual chase lacks its rule")?;
  if rule.after_minute!=60{return Err("Audit is bounded to the actual after60 chase".into());}
  let mut parent=target.clone();parent.policy.conditional_search=None;
  parent.label=target.label.strip_suffix(" / Wider search when not ahead after 60").unwrap_or(&target.label).into();
  let a=simulation_search::deploy(&initial,&parent)?;let b=simulation_search::deploy(&initial,&target)?;
  if match_checkpoint::state_digest(&a)?!=match_checkpoint::state_digest(&b)?{return Err("Policy-only chase changed deployed state".into());}
  // Match preparation_advice's base opponent policy too, although native AI ignores it.
  let seed=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,priority:Priority::Balanced,..Default::default()};
  let mut ra=Rules{policies:[seed.clone(),seed],..Default::default()};parent.configure_rules(&mut ra);
  let mut rb=ra.clone();target.configure_rules(&mut rb);
  // The fixture has no kickoff energy debit; keep this measurement explicit,
  // rather than reproducing private preparation-energy accounting here.
  if a.manager_motivation.as_ref().is_some_and(|m|m.boundaries[0].effects.iter().any(|e|e.squad_energy_spent!=0.)) {
   return Err("This audit requires zero kickoff energy debit".into());
  }
  let full_a=simulation::run(&a,&ra)?;let full_b=simulation::run(&b,&rb)?;
  if !full_a.complete || full_a.failure.is_some() || !full_b.complete || full_b.failure.is_some(){return Err("Actual raw pair did not complete".into());}
  let utility=full_b.metrics[0].utility(&advice.scoring_objectives,ftag_editor::cup_match::result_points(full_b.score,full_b.cup_result.as_ref(),0));
  if Some(utility)!=trial.utility{return Err("Raw target differs from the actual preparation trial".into());}
  let cut=full_a.events.iter().position(|e|e.team==0 && e.minute>=rule.after_minute as f32).ok_or("No after60 human root")?;
  if cut==0 || full_b.events.len()<cut{return Err("No reusable opening prefix".into());}
  let mut short_a=ra.clone();short_a.max_decisions=cut;let mut short_b=rb.clone();short_b.max_decisions=cut;
  let prefix_a=simulation::run(&a,&short_a)?;let prefix_b=simulation::run(&b,&short_b)?;
  if prefix_a.failure.is_some() || prefix_b.failure.is_some() || prefix_a.events.len()!=cut || prefix_b.events.len()!=cut{return Err("Prefix measurement did not reach exact cut".into());}
  let full_prefix=events(&full_a.events[..cut])?==events(&full_b.events[..cut])?;
  let stopped=events(&prefix_a.events)?==events(&full_a.events[..cut])? && events(&prefix_b.events)?==events(&full_b.events[..cut])?;
  let da=match_checkpoint::state_digest(&prefix_a.state)?;let db=match_checkpoint::state_digest(&prefix_b.state)?;
  let metrics_equal=serde_json::to_vec(&prefix_a.metrics).unwrap()==serde_json::to_vec(&prefix_b.metrics).unwrap();
  if !full_prefix || !stopped || da!=db || !metrics_equal || prefix_a.replays!=prefix_b.replays{return Err("The actual pre60 rules do not yield an exact shared prefix".into());}
  let basis=MetricBasis::capture(&b)?;let mut tail_rules=rb.clone();tail_rules.max_decisions-=cut;
  let tail=simulation::run(&prefix_a.state,&tail_rules)?;
  if !tail.complete || tail.failure.is_some(){return Err("Resumed raw target did not complete".into());}
  let mut combined=prefix_a.events.clone();combined.extend(tail.events.clone());
  let mut metrics=basis.between(&tail.state)?;
  for side in 0..2 {metrics[side].positional_xp=prefix_a.metrics[side].positional_xp+tail.metrics[side].positional_xp;}
  let final_exact=match_checkpoint::state_digest(&tail.state)?==match_checkpoint::state_digest(&full_b.state)?;
  let event_exact=events(&combined)?==events(&full_b.events)?;
  let metric_exact=serde_json::to_vec(&metrics).unwrap()==serde_json::to_vec(&full_b.metrics).unwrap();
  if !final_exact || !event_exact || !metric_exact || prefix_a.replays+tail.replays!=full_b.replays{return Err("Raw resumed target differs from full target".into());}
  let public_flags=prefix_a.manager_policy_opportunity()==prefix_b.manager_policy_opportunity() && prefix_a.reserve_quality_opportunity()==prefix_b.reserve_quality_opportunity();
  Some(Pair{parent_strategy:parent,target_strategy:target,actual_trial_utility:trial.utility.unwrap(),replayed_trial_utility:utility,
   parent:summary(&full_a)?,target:summary(&full_b)?,prefix:PrefixAudit{events:cut,human_decisions:full_a.events[..cut].iter().filter(|e|e.team==0).count(),
    cut_minute:full_a.events[cut].minute,source_prefix_replays:prefix_a.replays,target_prefix_replays:prefix_b.replays,
    source_private_cut:da,target_private_cut:db,full_prefix_events_exact:full_prefix,stopped_prefix_events_exact:stopped,prefix_metrics_exact:metrics_equal,
    remaining_target_replays:tail.replays,reconstructed_reported_replays:prefix_a.replays+tail.replays,
    resumed_events_exact:event_exact,resumed_private_final_exact:final_exact,resumed_metrics_exact:metric_exact,public_opportunity_flags_exact:public_flags,
    production_reuse_implemented:false}})
 }else{None};
 if frozen!=match_checkpoint::state_digest(&initial)? || bytes!=source.save.bytes || bytes!=std::fs::read(&i.source.path).map_err(|e|e.to_string())?{return Err("Raw audit changed source".into());}
 println!("{}",serde_json::to_string(&Output{raw_advice:advice,pair,source_unchanged:true}).map_err(|e|e.to_string())?);Ok(())
}
