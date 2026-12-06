//! Matched real Broad searches; replace one generic slot with skill-directed setup.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search::{self,Options},
    preparation_advice,follow_search::{self,ResultSet},follow_simulation,match_checkpoint,match_policy::Policy,turn_search::Priority};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf,time::Instant};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,
    #[serde(default)] expected_baseline_digest:Option<String>,#[serde(default)] directed_first:bool,
    #[serde(default)] allocation:Allocation}
#[derive(Clone,Copy,Default,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
enum Allocation {#[default] Early,Protected,Contributions}
#[derive(Serialize)]
struct Output {baseline:ResultSet,directed:ResultSet,baseline_final_digest:String,selected_final_digest:String,
    baseline_replay:follow_simulation::Evaluation,selected_replay:follow_simulation::Evaluation,
    prefix_evaluations_exact:usize,save_and_input_unchanged:bool,baseline_ms:u64,directed_ms:u64,directed_first:bool,allocation:Allocation}
fn normalize<T:Serialize+?Sized>(value:&T)->Result<serde_json::Value,String> {
    fn walk(v:&mut serde_json::Value) {match v {serde_json::Value::Object(m)=>{
        m.remove("elapsed_ms");for x in m.values_mut(){walk(x);}
    },serde_json::Value::Array(xs)=>for x in xs {walk(x);},_=>{}}}
    let mut v=serde_json::to_value(value).map_err(|e|e.to_string())?;walk(&mut v);Ok(v)
}
fn replay(state:&State,strategy:&Strategy,weights:Objectives)->Result<follow_simulation::Evaluation,String> {
    let deployed=simulation_search::deploy(state,strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    let direct=follow_simulation::run(&deployed,&rules,&plan,weights,true)?;
    if !direct.game.complete || direct.game.failure.is_some() {return Err("Independent recommendation did not complete".into());}
    let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,weights)?.review(weights)?.evaluation;
    let events=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,
        e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,e.utility,e.game.replays)).map_err(|e|e.to_string());
    if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&retained.game.state)?
        || events(&direct)?!=events(&retained)? {return Err("Selected private state/events/metrics/utility/forecast replay differs".into());}
    Ok(direct)
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;
    let session=Session::open(i.path.clone())?;let original=session.save.bytes.clone();
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
    let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
    let seed=preparation_advice::advise_with_health_candidate(&state,Priority::Balanced)?;
    let options=Options{generations:1,candidates_per_generation:4,elites:1,match_budget:30};
    let run=|directed|->Result<(ResultSet,u64),String>{
        let start=Instant::now();
        let result=if directed {match i.allocation {
            Allocation::Early=>follow_search::optimize_with_directed_attack(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),seed.scoring_objectives,&options)?,
            Allocation::Protected|Allocation::Contributions=>follow_search::optimize_with_protected_attack(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),seed.scoring_objectives,&options,matches!(i.allocation,Allocation::Contributions))?,
        }}
            else {follow_search::optimize_with_formation_diversity(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),seed.scoring_objectives,&options)?};
        Ok((result,start.elapsed().as_millis() as u64))
    };
    let ((baseline,baseline_ms),(directed,directed_ms))=if i.directed_first {let b=run(true)?;let a=run(false)?;(a,b)}else{(run(false)?,run(true)?)};
    let review=directed.formation.as_ref().and_then(|f|f.directed_attack.as_ref()).ok_or("Missing directed review")?;
    let n=review.prefix_evaluations;
    if baseline.search.matches>30 || directed.search.matches>30 || review.inspected>16 || review.proposed>1 {return Err("Budget or model bound exceeded".into());}
    if review.protected_response_units==5 && 30-review.used_before_response.ok_or("Missing response work")?<5 {
        return Err("Protected expert-response budget was consumed by formation comparisons".into());
    }
    if baseline.search.evaluations.len()<n || normalize(&baseline.search.evaluations[..n])?!=normalize(&directed.search.evaluations[..n])? {
        return Err("Directed run changed the pre-insertion evaluations".into());
    }
    let old=&baseline.search.evaluations[baseline.search.selected.ok_or("No completed Broad control")?];
    let selected=&directed.search.evaluations[directed.search.selected.ok_or("No completed directed plan")?];
    if !old.complete || !selected.complete {return Err("Selected advice is incomplete".into());}
    // A regression against the baseline is an experimental result, not an error.
    let baseline_replay=replay(&state,&old.strategy,seed.scoring_objectives)?;
    let baseline_final_digest=match_checkpoint::state_digest(&baseline_replay.game.state)?;
    if i.expected_baseline_digest.as_ref().is_some_and(|h|*h!=baseline_final_digest) {return Err("Frozen Broad private control changed".into());}
    if baseline_replay.utility!=old.worst_utility {return Err("Broad replay utility differs".into());}
    let semantic=|s:&Strategy|serde_json::to_vec(&(&s.policy,&s.objectives,&s.management,&s.talks,&s.lineup,&s.edits)).map_err(|e|e.to_string());
    let selected_replay=if semantic(&selected.strategy)?==semantic(&old.strategy)? {baseline_replay.clone()}
        else {replay(&state,&selected.strategy,seed.scoring_objectives)?};
    if selected_replay.utility!=selected.worst_utility {return Err("Directed replay utility differs".into());}
    let selected_final_digest=match_checkpoint::state_digest(&selected_replay.game.state)?;
    if frozen!=match_checkpoint::state_digest(&state)? || session.save.bytes!=original || std::fs::read(&i.path).map_err(|e|e.to_string())?!=bytes {
        return Err("Save or source kickoff changed".into());
    }
    println!("{}",serde_json::to_string(&Output{baseline,directed,baseline_final_digest,selected_final_digest,
        baseline_replay,selected_replay,prefix_evaluations_exact:n,save_and_input_unchanged:true,baseline_ms,directed_ms,directed_first:i.directed_first,allocation:i.allocation}).map_err(|e|e.to_string())?);
    Ok(())
}
