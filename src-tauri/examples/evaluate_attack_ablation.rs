//! Three-arm matched allocation and contribution-prior experiment.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search::{self,Options},
    preparation_advice,follow_search::{self,ResultSet},follow_simulation,match_checkpoint,match_policy::Policy,turn_search::Priority};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf,time::Instant};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,
    expected_baseline_digest:String,#[serde(default)] order:usize}
#[derive(Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
enum Kind {Baseline,Protected,Contributions}
#[derive(Serialize)]
struct Arm {kind:Kind,result:ResultSet,elapsed_ms:u64,selected_replay:follow_simulation::Evaluation,selected_final_digest:String}
#[derive(Serialize)]
struct Output {arms:Vec<Arm>,prefix_evaluations_exact:usize,save_and_input_unchanged:bool,order:usize}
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
    let orders=[[0,1,2],[1,2,0],[2,0,1],[0,2,1],[2,1,0],[1,0,2]];
    let kinds=[Kind::Baseline,Kind::Protected,Kind::Contributions];let mut searches=vec![];
    for index in orders[i.order%orders.len()] {
        let kind=kinds[index];let start=Instant::now();
        let result=if kind==Kind::Baseline {
            follow_search::optimize_with_formation_diversity(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),seed.scoring_objectives,&options)?
        }else {
            follow_search::optimize_with_protected_attack(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),seed.scoring_objectives,&options,kind==Kind::Contributions)?
        };
        searches.push((kind,result,start.elapsed().as_millis() as u64));
    }
    let baseline=&searches.iter().find(|(kind,_,_)|*kind==Kind::Baseline).ok_or("Missing baseline")?.1;
    let mut prefix=None;
    for (kind,result,_) in &searches {
        if result.search.matches>30 {return Err("Refinement budget exceeded".into());}
        if *kind==Kind::Baseline {continue;}
        let review=result.formation.as_ref().and_then(|f|f.directed_attack.as_ref()).ok_or("Missing research review")?;
        if review.inspected>16 || review.proposed>1 {return Err("Static model bound exceeded".into());}
        if review.protected_response_units==5 && 30-review.used_before_response.ok_or("Missing response accounting")?<5 {
            return Err("Reserved expert response was consumed by formation comparisons".into());
        }
        let n=review.prefix_evaluations;
        if prefix.is_some_and(|old|old!=n) || baseline.search.evaluations.len()<n
            || normalize(&baseline.search.evaluations[..n])?!=normalize(&result.search.evaluations[..n])? {
            return Err("Pre-insertion evaluations changed".into());
        }
        prefix=Some(n);
    }
    searches.sort_by_key(|(kind,_,_)|kinds.iter().position(|k|k==kind).unwrap());
    let mut cache=Vec::<(Vec<u8>,follow_simulation::Evaluation)>::new();let mut arms=vec![];
    for (kind,result,elapsed_ms) in searches {
        let selected=&result.search.evaluations[result.search.selected.ok_or("No completed selection")?];
        if !selected.complete || selected.outcomes.len()!=1 {return Err("Unscored recommendation selected".into());}
        let s=&selected.strategy;
        let key=serde_json::to_vec(&(&s.policy,&s.objectives,&s.management,&s.talks,&s.lineup,&s.edits)).map_err(|e|e.to_string())?;
        let selected_replay=if let Some((_,old))=cache.iter().find(|(k,_)|*k==key) {old.clone()}else {
            let game=replay(&state,s,seed.scoring_objectives)?;cache.push((key,game.clone()));game
        };
        let outcome=&selected.outcomes[0];let g=&selected_replay.game;
        if serde_json::to_vec(&(&outcome.metrics,outcome.score,&outcome.cup_result,outcome.utility,outcome.replays)).map_err(|e|e.to_string())?
            !=serde_json::to_vec(&(&g.metrics[0],g.score,&g.cup_result,selected_replay.utility.ok_or("Missing replay score")?,g.replays)).map_err(|e|e.to_string())? {
            return Err("Independent full replay differs from selected search outcome".into());
        }
        let selected_final_digest=match_checkpoint::state_digest(&g.state)?;
        if kind==Kind::Baseline && selected_final_digest!=i.expected_baseline_digest {return Err("Old private Broad golden changed".into());}
        arms.push(Arm{kind,result,elapsed_ms,selected_replay,selected_final_digest});
    }
    if frozen!=match_checkpoint::state_digest(&state)? || session.save.bytes!=original || std::fs::read(&i.path).map_err(|e|e.to_string())?!=bytes {
        return Err("Save or source kickoff changed".into());
    }
    println!("{}",serde_json::to_string(&Output{arms,prefix_evaluations_exact:prefix.ok_or("Missing matched prefix")?,save_and_input_unchanged:true,order:i.order}).map_err(|e|e.to_string())?);
    Ok(())
}
