//! In-process extra search only while drawing/trailing; preserve all priorities.
use ftag_editor::{simulation::{self,State,Rules,Report},simulation_adversarial::Strategy,
    simulation_metrics,turn_search::Priority};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};

#[derive(Clone,Copy,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
enum Condition {Trailing,NotAhead}
impl Condition {
    fn index(self)->usize {match self {Self::Trailing=>0,Self::NotAhead=>1}}
    fn active(self,score:[f32;2])->bool {match self {Self::Trailing=>score[0]<score[1],Self::NotAhead=>score[0]<=score[1]}}
}
#[derive(Deserialize,Serialize)]
struct Schedule {label:String,after_minute:u8,when:Condition,beam_width:usize,max_actions:usize,replay_budget:usize}
#[derive(Serialize)]
struct Change {event:usize,minute:f32,score:[f32;2],priority:Priority}
struct Stepped {report:Report,opportunities:[bool;2],changes:Vec<Change>,active_decisions:usize}
fn fingerprint(s:&State)->Result<Vec<u8>,String> {
    let caches:Vec<_>=s.contact_context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(s,caches)).map_err(|e|e.to_string())
}
fn event_fingerprint(r:&Report)->Result<Vec<u8>,String> {
    let private:Vec<_>=r.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect();
    serde_json::to_vec(&(&r.events,private)).map_err(|e|e.to_string())
}
fn stepped(initial:&State,rules:&Rules,schedule:Option<&Schedule>)->Result<Stepped,String> {
    let mut state=initial.clone();let mut events=vec![];let mut xp=[0.;2];let mut replays=0;let mut decisions=0;
    let mut opportunities=[false;2];let mut changes=vec![];let mut active_decisions=0;let mut last_priority=rules.policies[0].priority;
    for _ in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().ok_or("Missing clock")?;
        if clock.terminated && clock.period==1 {state=simulation::start_second_half(&state,rules)?;}
        let clock=state.contact_context.turn_state.as_ref().unwrap();
        let finishing=clock.terminated && clock.period>=2;
        let minute=state.contact_context.game.duration+clock.duration_base;
        let score=simulation::score(&state);
        let active=state.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
            .map_or_else(||state.contact_context.active_team(),|p|p.active_team);
        let human=state.sides[active as usize]==0 && !finishing;
        if human && minute>=60. {
            opportunities[0]|=Condition::Trailing.active(score);opportunities[1]|=Condition::NotAhead.active(score);
        }
        let enabled=schedule.is_some_and(|s|minute>=s.after_minute as f32 && s.when.active(score));
        let mut next_rules=rules.clone();
        if enabled {
            let s=schedule.unwrap();next_rules.policies[0].beam_width=s.beam_width;
            next_rules.policies[0].max_actions=s.max_actions;next_rules.policies[0].replay_budget=s.replay_budget;
        }
        let selected=if human {next_rules.policies[0].effective(&state.contact_context,active)?.priority}else{rules.policies[0].priority};
        if human && enabled {active_decisions+=1;}
        if human && selected!=last_priority {
            changes.push(Change{event:events.len(),minute,score,priority:selected});last_priority=selected;
        }
        next_rules.max_decisions=if finishing {rules.max_decisions.saturating_sub(decisions).max(1)}else{1};
        let mut out=simulation::run(&state,&next_rules)?;
        for club in 0..2 {xp[club]+=out.metrics[club].positional_xp;}
        replays+=out.replays;decisions+=out.decisions;
        let empty=out.events.is_empty();events.append(&mut out.events);
        if out.complete || out.failure.is_some() || finishing || empty || decisions>=rules.max_decisions {
            out.metrics=simulation_metrics::between(initial,&out.state)?;
            for club in 0..2 {out.metrics[club].positional_xp=xp[club];}
            out.events=events;out.replays=replays;out.decisions=decisions;
            return Ok(Stepped{report:out,opportunities,changes,active_decisions});
        }
        state=out.state;
    }
    Err("Stepwise diagnostic exceeded the full match decision limit".into())
}
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let v:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
    let strategy:Strategy=serde_json::from_value(v["strategy"].clone()).map_err(|e|e.to_string())?;
    let schedules:Vec<Schedule>=serde_json::from_value(v["schedules"].clone()).map_err(|e|e.to_string())?;
    if schedules.len()>2 || schedules.iter().any(|s|s.after_minute!=60 || (s.beam_width,s.max_actions,s.replay_budget)!=(2,5,126) || s.label.len()>100) {
        return Err("This study requires at most two frozen 60-minute 2x5/126 drawing/trailing schedules".into());
    }
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let deployed=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let before=fingerprint(&deployed)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let baseline=simulation::run(&deployed,&rules)?;
    let control=stepped(&deployed,&rules,None)?;
    let state_exact=fingerprint(&baseline.state)?==fingerprint(&control.report.state)?;
    let events_exact=event_fingerprint(&baseline)?==event_fingerprint(&control.report)?;
    let metrics_exact=serde_json::to_vec(&baseline.metrics).unwrap()==serde_json::to_vec(&control.report.metrics).unwrap();
    let cup_exact=serde_json::to_vec(&baseline.cup_result).unwrap()==serde_json::to_vec(&control.report.cup_result).unwrap();
    if !state_exact || !events_exact || !metrics_exact || !cup_exact || baseline.complete!=control.report.complete {
        return Err(format!("Stepwise control mismatch: state={state_exact} events={events_exact} metrics={metrics_exact} cup={cup_exact}"));
    }
    let mut rows=vec![];
    if baseline.complete && baseline.failure.is_none() {
        for schedule in schedules {
            if !control.opportunities[schedule.when.index()] {
                rows.push(serde_json::json!({"schedule":schedule,"attempted":false,"reason":"Condition never activates on unchanged path"}));continue;
            }
            if (schedule.beam_width,schedule.max_actions,schedule.replay_budget)==(strategy.policy.beam_width,strategy.policy.max_actions,strategy.policy.replay_budget) {
                rows.push(serde_json::json!({"schedule":schedule,"attempted":false,"reason":"Same as original search settings"}));continue;
            }
            let result=stepped(&deployed,&rules,Some(&schedule))?;
            rows.push(serde_json::json!({"schedule":schedule,"attempted":true,"report":result.report,
                "changes":result.changes,"active_human_decisions":result.active_decisions}));
        }
    }
    if fingerprint(&deployed)?!=before {return Err("Diagnostic mutated its original kickoff".into());}
    println!("{}",serde_json::json!({"baseline":baseline,"control":{
        "full_state_rng_and_private_player_caches_exact":state_exact,"events_and_private_step_effects_exact":events_exact,
        "metrics_exact":metrics_exact,"cup_exact":cup_exact,"chase_opportunities":control.opportunities},
        "rows":rows,"original_kickoff_unchanged":true,"product_policy_changed":false}));
    Ok(())
}
