//! Source-backed conditional skill inspection and old complete-match goldens.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,formation_matchup,follow_simulation,match_policy::Policy,match_checkpoint};
use serde::{Serialize,Deserialize};use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,
 strategy:Strategy,requested:Objectives,expected_matchup:serde_json::Value,expected_private:String,expected_public:serde_json::Value}
#[derive(Serialize)]
struct Output {matchup:formation_matchup::Assessment,legacy_exact:bool,private_final:String,public_exact:bool,full_retained_exact:bool,source_unchanged:bool,inspection_ms:f64}
fn value<T:Serialize>(v:&T)->Result<serde_json::Value,String> {serde_json::from_str(&serde_json::to_string(v).map_err(|e|e.to_string())?).map_err(|e|e.to_string())}
fn public(e:&follow_simulation::Evaluation)->Result<serde_json::Value,String> {
 // Keep native f32 serialization, rather than widening through json!(...).
 let mut v=value(e)?;let o=v.as_object_mut().unwrap();o.retain(|k,_|["events","metrics","score","cup_result","utility","replays"].contains(&k.as_str()));Ok(v)
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let deployed=simulation_search::deploy(&state,&i.strategy)?;let before=match_checkpoint::state_digest(&deployed)?;let start=std::time::Instant::now();
 let matchup=formation_matchup::assess_for_advice(&deployed)?;let inspection_ms=start.elapsed().as_secs_f64()*1000.;
 let mut old=value(&matchup)?;for key in ["finishing_skills","opponent_finishing_skills","finishing_skill_issues"] {old.as_object_mut().unwrap().remove(key);}
 let legacy_exact=old==i.expected_matchup && value(&formation_matchup::assess(&deployed)?)?==i.expected_matchup;
 if !legacy_exact {return Err("Legacy formation/shot assessment changed".into());}
 if before!=match_checkpoint::state_digest(&deployed)? {return Err("Skill inspection changed private deployed state".into());}
 let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
 let plan=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let full=follow_simulation::run(&deployed,&rules,&plan,i.requested,true)?;
 if !full.game.complete || full.game.failure.is_some() {return Err("Old completed control no longer completes".into());}
 let private_final=match_checkpoint::state_digest(&full.game.state)?;let public_exact=public(&full)?==i.expected_public;
 if private_final!=i.expected_private || !public_exact {return Err("Old private/public complete-match golden changed".into());}
 let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,i.requested)?.review(i.requested)?.evaluation;
 let metadata=|e:&follow_simulation::Evaluation|serde_json::to_vec(&e.game.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>()).map_err(|e|e.to_string());
 let full_retained_exact=private_final==match_checkpoint::state_digest(&retained.game.state)? && public(&full)?==public(&retained)? && metadata(&full)?==metadata(&retained)?;
 if !full_retained_exact {return Err("Full/retained private metadata or outcome differs".into());}
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && before==match_checkpoint::state_digest(&deployed)? && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Skill verification modified source".into());}
 println!("{}",serde_json::to_string(&Output{matchup,legacy_exact,private_final,public_exact,full_retained_exact,source_unchanged,inspection_ms}).map_err(|e|e.to_string())?);Ok(())
}
