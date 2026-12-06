//! Reproduce an audited late crossing opportunity and its full-match tradeoff.
use ftag_editor::{editor::Session,simulation::{self,Rules,Objectives,FirstDecision},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,follow_simulation,
    match_policy::{self,Policy,Clubs},match_checkpoint,match_ledger};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,requested:Objectives,expected_final_digest:String,expected_utility:f64,
    expected_period:u8,expected_minute:f32,alternatives:Vec<FirstDecision>,#[serde(default)] macros:Vec<Vec<FirstDecision>>}
#[derive(Serialize)]
struct Trial {label:String,choices:Vec<FirstDecision>,report:simulation::Report,comparison_metrics:[ftag_editor::simulation_metrics::TeamMetrics;2],
    forced_prefix:Vec<ftag_editor::turn_search::Step>,utility:f64,final_digest:String}
#[derive(Serialize)]
struct Output {baseline_choice:FirstDecision,follow_final_digest:String,follow_utility:Option<f64>,period:u8,minute:f32,
    root_score:[f32;2],human_side:usize,trials:Vec<Trial>,save_and_input_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
    let original=session.save.bytes.clone();let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,
        i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
    let frozen=match_checkpoint::state_digest(&state)?;let deployed=simulation_search::deploy(&state,&i.strategy)?;
    let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
    let plan=Policy{label:i.strategy.label,policy:i.strategy.policy,objectives:i.strategy.objectives,management:i.strategy.management};
    let prepared=follow_simulation::prepare_to_review(&deployed,&rules,&plan,i.requested)?;
    let follow=prepared.review(i.requested)?.evaluation;let follow_final_digest=match_checkpoint::state_digest(&follow.game.state)?;
    if follow_final_digest!=i.expected_final_digest || follow.utility!=Some(i.expected_utility) {return Err("Frozen full Follow result differs".into());}
    let root=&prepared.control().game.state;
    // Identical live-advisor accounting projection: drop manager history after
    // halftime, restore explicit AI/cup facts and clear execution ability cache.
    let mut current=match_ledger::accounting_state(&root.scene,&root.draw_snapshot,&root.contact_context)?;
    for p in current.contact_context.players.values_mut(){p.ability_state=None;}
    current.native_ai_snapshot=root.native_ai_snapshot.clone();current.cup=root.cup.clone();
    let clock=current.contact_context.turn_state.as_ref().ok_or("Missing root clock")?;
    let period=clock.period;let minute=current.contact_context.game.duration+clock.duration_base;
    if period!=i.expected_period || minute!=i.expected_minute {return Err("Not the recorded first endgame root".into());}
    let side=simulation_search::human_side(&current)?;
    let text=|s:usize,k:&str|->Result<String,String>{current.contact_context.restarts[s].roster.as_ref().ok_or("Missing club")?.team_fields.iter()
        .find(|(key,_)|key==k).and_then(|(_,v)|match v {ftag_editor::roster::Value::Text(s)=>Some(s.clone()),_=>None}).ok_or("Missing club identity".into())};
    let clubs=Clubs{human:text(side,"name")?,opponent:text(1-side,"name")?,human_country:Some(text(side,"country")?),opponent_country:Some(text(1-side,"country")?)};
    let advice=match_policy::evaluate(&current.scene,&current.draw_snapshot,&current.contact_context,&plan,&clubs,
        current.native_ai_snapshot.as_ref().ok_or("Missing native AI")?,true)?;
    let baseline_choice=FirstDecision::from_step(advice.lines.first().and_then(|l|l.steps.first()).ok_or("Missing baseline policy step")?)?;
    let mut choices=vec![("unchanged_policy".to_string(),vec![baseline_choice.clone()],false)];
    for (n,c) in i.alternatives.into_iter().enumerate() {choices.push((format!("recorded_alternative_{n}"),vec![c],false));}
    for (n,c) in i.macros.into_iter().enumerate() {choices.push((format!("forced_macro_{n}"),c,true));}
    rules.max_decisions=rules.max_decisions.min(1500);let mut trials=vec![];
    for (label,choices,force) in choices {
        if choices.is_empty() || choices.len()>2 {return Err("Expected one decision or a two-action macro".into());}
        let mut prefix=current.clone();let mut forced_prefix=vec![];let mut xp=[0.;2];
        if force {for choice in &choices {
            let one=simulation::run_with_first_decision(&prefix,&Rules{max_decisions:1,..rules.clone()},choice)?;
            if one.failure.is_some() || one.events.len()!=1 || one.complete {return Err("Forced prefix did not execute as one nonterminal operation".into());}
            for s in 0..2 {xp[s]+=one.metrics[s].positional_xp;}
            forced_prefix.push(one.events[0].step.clone());prefix=one.state;
        }}
        let report=if force {simulation::run(&prefix,&rules)?}else{simulation::run_with_first_decision(&current,&rules,&choices[0])?};
        if !report.complete || report.failure.is_some() {return Err("Endgame counterfactual did not complete".into());}
        let points=ftag_editor::cup_match::result_points(report.score,report.cup_result.as_ref(),0);
        let mut comparison_metrics=ftag_editor::simulation_metrics::between(&current,&report.state)?;
        for s in 0..2 {comparison_metrics[s].positional_xp=xp[s]+report.metrics[s].positional_xp;}
        let utility=comparison_metrics[0].utility(&i.requested,points);let final_digest=match_checkpoint::state_digest(&report.state)?;
        trials.push(Trial{label,choices,report,comparison_metrics,forced_prefix,utility,final_digest});
    }
    let unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==original && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
    if !unchanged {return Err("Endgame explanation changed source input".into());}
    let root_score=std::array::from_fn(|s|current.contact_context.restarts[s].roster.as_ref().map_or(0.,|r|r.score));
    println!("{}",serde_json::to_string(&Output{baseline_choice,follow_final_digest,follow_utility:follow.utility,period,minute,root_score,
        human_side:side,trials,save_and_input_unchanged:unchanged}).map_err(|e|e.to_string())?);Ok(())
}
