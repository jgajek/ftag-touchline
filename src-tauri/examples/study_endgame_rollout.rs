//! One bounded endgame fork per match; preserve private state and all native AI.
use ftag_editor::{simulation::{self,State,Rules,Report,FirstDecision,Event,Objectives},
    simulation_adversarial::Strategy,simulation_metrics::{self,TeamMetrics},turn_search};
use std::{collections::BTreeSet,io::{self,Read}};
fn fingerprint(s:&State)->Vec<u8> {
    let caches:Vec<_>=s.contact_context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(s,caches)).unwrap()
}
fn event_bytes(prefix:&[Event],suffix:&[Event])->Vec<u8> {
    let events:Vec<_>=prefix.iter().chain(suffix).collect();
    let private:Vec<_>=events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect();
    serde_json::to_vec(&(events,private)).unwrap()
}
fn metrics(initial:&State,report:&Report,prefix_xp:[f64;2])->Result<[TeamMetrics;2],String> {
    let mut m=simulation_metrics::between(initial,&report.state)?;
    for i in 0..2 {m[i].positional_xp=prefix_xp[i]+report.metrics[i].positional_xp;}
    Ok(m)
}
fn utility(report:&Report,m:&[TeamMetrics;2],weights:&Objectives)->Option<f64> {
    (report.complete && report.failure.is_none()).then(||m[0].utility(weights,
        ftag_editor::cup_match::result_points(report.score,report.cup_result.as_ref(),0)))
}
fn main()->Result<(),String> {
    let mut text=String::new();io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
    let input:serde_json::Value=serde_json::from_str(&text).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(input["state"].clone()).map_err(|e|e.to_string())?;
    let strategy:Strategy=serde_json::from_value(input["strategy"].clone()).map_err(|e|e.to_string())?;
    let weights:Objectives=serde_json::from_value(input["weights"].clone()).map_err(|e|e.to_string())?;weights.validate()?;
    let after=input["after_minute"].as_u64().ok_or("Missing declared endgame threshold")?;
    if after!=80 {return Err("This experiment fixes the first human root at minute80+".into());}
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let prepared=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let full=simulation::run(&prepared,&rules)?;
    if !full.complete || full.failure.is_some() {return Err("Original plan did not complete".into());}
    let mut state=prepared.clone();let mut prefix=vec![];let mut prefix_xp=[0.;2];let mut prefix_replays=0;
    for _ in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().ok_or("Missing clock")?;
        if clock.terminated {
            if clock.period==1 {state=simulation::start_second_half(&state,&rules)?;}else{break;}
        }
        let c=&state.contact_context;let clock=c.turn_state.as_ref().unwrap();
        let minute=c.game.duration+clock.duration_base;
        let active=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        if state.sides[active as usize]==0 && minute>=after as f32 {
            let before=fingerprint(&state);let baseline=simulation::run(&state,&rules)?;
            let whole=metrics(&prepared,&baseline,prefix_xp)?;
            if fingerprint(&baseline.state)!=fingerprint(&full.state) || event_bytes(&prefix,&baseline.events)!=event_bytes(&[],&full.events)
                || serde_json::to_vec(&whole).unwrap()!=serde_json::to_vec(&full.metrics).unwrap()
                || prefix_replays+baseline.replays!=full.replays {return Err("Unchanged endgame control differs".into());}
            let step=baseline.events.first().ok_or("No endgame operation")?;
            let first=match FirstDecision::from_step(&step.step) {Ok(v)=>v,Err(reason)=>{
                println!("{}",serde_json::json!({"full":full,"root_supported":false,"minute":minute,"reason":reason}));return Ok(());
            }};
            let same=simulation::run_with_first_decision(&state,&rules,&first)?;
            if fingerprint(&same.state)!=fingerprint(&baseline.state) || event_bytes(&[],&same.events)!=event_bytes(&[],&baseline.events)
                || serde_json::to_vec(&same.metrics).unwrap()!=serde_json::to_vec(&baseline.metrics).unwrap()
                || serde_json::to_vec(&same.cup_result).unwrap()!=serde_json::to_vec(&baseline.cup_result).unwrap() {
                return Err("Same-first replay differs from the original continuation".into());
            }
            let mut options=rules.policies[0].effective(c,active)?.into_owned();
            // Proposal ranking only. Actual forks retain every original policy.
            options.score_tactics=None;options.conditional_search=None;options.native_reply_review=false;
            options.native_health_review=false;options.setpiece_route_review=false;options.corner_route_review=false;
            options.beam_width=4;options.max_actions=3;options.replay_budget=120;options.results=10;
            let proposals=turn_search::evaluate_with_ai(&state.scene,&state.draw_snapshot,c,options,state.native_ai_snapshot.as_ref());
            let mut seen=BTreeSet::new();seen.insert(serde_json::to_vec(&first).unwrap());
            let mut rows=vec![];let mut proposal_json=None;let mut proposal_error=None;
            if let Ok(ref generated)=proposals {
                for line in &generated.lines {
                    if rows.len()>=4 {break;}
                    let Some(step)=line.steps.first() else{continue};
                    let Ok(choice)=FirstDecision::from_step(step) else{continue};
                    if !seen.insert(serde_json::to_vec(&choice).unwrap()) {continue;}
                    let report=simulation::run_with_first_decision(&state,&rules,&choice);
                    match report {
                        Ok(report)=>{
                            let m=metrics(&prepared,&report,prefix_xp)?;
                            rows.push(serde_json::json!({"choice":choice,"complete":report.complete && report.failure.is_none(),
                                "whole_metrics":m,"whole_utility":utility(&report,&m,&weights),"report":report}));
                        },
                        Err(error)=>rows.push(serde_json::json!({"choice":choice,"complete":false,"whole_utility":null,"error":error})),
                    }
                }
                proposal_json=Some(serde_json::to_value(generated).unwrap());
            }else if let Err(error)=proposals {proposal_error=Some(error);}
            if fingerprint(&state)!=before {return Err("Forking mutated the original checkpoint".into());}
            println!("{}",serde_json::json!({"full":full,"root_supported":true,"root":state,"minute":minute,
                "prefix_operations":prefix.len(),"prefix_xp":prefix_xp,"prefix_forecasts":prefix_replays,
                "baseline":baseline,"baseline_whole_metrics":whole,"baseline_whole_utility":utility(&baseline,&whole,&weights),
                "same_first":same,"baseline_first":first,"proposals":proposal_json,"proposal_error":proposal_error,"rows":rows,
                "private_whole_control_exact":true,"same_first_state_rng_private_caches_events_metrics_exact":true,
                "original_checkpoint_unchanged":true,
                "work_note":"Proposal replay fields are separate counters and do not include all discarded reply analysis. Continuation forecasts, validation replays and proposal counters must not be confused with CPU time."}));
            return Ok(());
        }
        let mut one=simulation::run(&state,&Rules{max_decisions:1,..rules.clone()})?;
        if one.failure.is_some() || one.events.is_empty() {return Err("Unchanged prefix stopped before its endgame root".into());}
        for i in 0..2 {prefix_xp[i]+=one.metrics[i].positional_xp;}
        prefix_replays+=one.replays;prefix.append(&mut one.events);state=one.state;
    }
    println!("{}",serde_json::json!({"full":full,"root_supported":false,"reason":"No active human root at minute80+"}));
    Ok(())
}
