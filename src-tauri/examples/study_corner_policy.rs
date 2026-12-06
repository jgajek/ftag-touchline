//! Read-only diagnostic: compare actual native corner replies at an in-process
//! match checkpoint. Retain private execution caches instead of round-tripping it.
use ftag_editor::{discipline::Captured,simulation::{self,Rules,State,FirstDecision},
    simulation_adversarial::Strategy,turn_search};
use std::io::{self,Read};
#[derive(serde::Deserialize)]
struct Route {label:String,decisions:Vec<FirstDecision>}
fn fingerprint(s:&State)->Result<Vec<u8>,String> {
    let caches:Vec<_>=s.contact_context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(s,caches)).map_err(|e|e.to_string())
}
fn score(c:&Captured,sides:[u8;2])->[f32;2] {
    let mut result=[0.;2];for side in 0..2 {result[sides[side] as usize]=c.restarts[side].roster.as_ref().map_or(0.,|r|r.score);}result
}
fn native_reply(s:&State,human:usize)->serde_json::Value {
    let Some(ai)=s.native_ai_snapshot.as_ref() else{return serde_json::json!({"known":false,"error":"Missing native AI"})};
    match ftag_editor::native_ai_forecast::forecast(&s.scene,&s.draw_snapshot,&s.contact_context,ai,(1-human) as u8) {
        Ok(f)=>serde_json::json!({"known":true,"score":score(&f.contact_context,s.sides),"stop":f.stop,
            "steps":f.steps,"native_operations":f.steps.len(),"selection_draws":f.selection_draws,
            "action_rng_index":f.draw_snapshot.generator.index,"selection_rng_index":f.native_ai_snapshot.generator.index}),
        Err(error)=>serde_json::json!({"known":false,"error":error}),
    }
}
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let v:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
    let strategy:Strategy=serde_json::from_value(v["strategy"].clone()).map_err(|e|e.to_string())?;
    let budgets:Vec<usize>=serde_json::from_value(v.get("budgets").cloned().unwrap_or(serde_json::json!([24,48,72])))
        .map_err(|e|e.to_string())?;
    let routes:Vec<Route>=serde_json::from_value(v.get("routes").cloned().unwrap_or(serde_json::json!([]))).map_err(|e|e.to_string())?;
    if budgets.len()>4 || budgets.iter().any(|b|!(8..=128).contains(b)) || routes.len()>64
        || routes.iter().any(|r|r.decisions.is_empty() || r.decisions.len()>3)
        || budgets.is_empty() && routes.is_empty(){return Err("Invalid diagnostic bounds".into());}
    let finish=v.get("finish_routes").and_then(|v|v.as_bool()).unwrap_or(false);
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let mut state=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    for prefix in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().ok_or("Missing clock")?;
        if clock.terminated {if clock.period==1 {state=simulation::start_second_half(&state,&rules)?;}else{break;}}
        let human=ftag_editor::simulation_search::human_side(&state)?;
        let defensive=state.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
            .is_some_and(|p|p.kind=="corner" && p.active_team as usize==human && p.kick_team as usize!=human);
        if defensive {
            let before=fingerprint(&state)?;
            let baseline=simulation::run(&state,&Rules{max_decisions:1,..rules.clone()})?;
            if baseline.events.len()!=1 {return Err(format!("Baseline operation failed: {}",baseline.stop));}
            let mut rows=vec![];
            for budget in budgets {
                let options=turn_search::Options{beam_width:2,max_actions:3,replay_budget:budget,results:1,
                    priority:strategy.policy.priority,..Default::default()};
                let advice=turn_search::evaluate_with_ai(&state.scene,&state.draw_snapshot,&state.contact_context,
                    options,state.native_ai_snapshot.as_ref())?;
                let mut trial=state.clone();let mut decisions=vec![];
                let line=advice.lines.first().ok_or("Corner search returned no line")?;
                for step in &line.steps {
                    let decision=FirstDecision::from_step(step)?;
                    let replay=simulation::run_with_first_decision(&trial,&Rules{max_decisions:1,..rules.clone()},&decision)?;
                    if replay.events.len()!=1 {return Err(format!("Counterfactual operation failed: {}",replay.stop));}
                    decisions.push(decision);trial=replay.state;
                }
                let pending=trial.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
                    .is_some_and(|p|p.active_team as usize==human);
                let reply=if pending {serde_json::json!({"known":false,"error":"Human setup remains incomplete"})}
                    else{native_reply(&trial,human)};
                rows.push(serde_json::json!({"budget":budget,"local_human_forecasts":advice.replays,
                    "decisions":decisions,"line":line,"native_reply":reply}));
            }
            let mut route_rows=vec![];
            for route in routes {
                let evaluated=(||->Result<serde_json::Value,String>{
                    let mut trial=state.clone();let mut decisions=route.decisions;
                    for decision in &decisions {
                        let replay=simulation::run_with_first_decision(&trial,&Rules{max_decisions:1,..rules.clone()},decision)?;
                        if replay.events.len()!=1 {return Err(format!("Route operation failed: {}",replay.stop));}
                        trial=replay.state;
                    }
                    if trial.contact_context.restarts.iter().find_map(|r|r.phase.as_ref()).is_some_and(|p|p.active_team as usize==human) {
                        let skip=FirstDecision::Restart{choice:ftag_editor::restart_decisions::Choice::Skip};
                        let replay=simulation::run_with_first_decision(&trial,&Rules{max_decisions:1,..rules.clone()},&skip)?;
                        if replay.events.len()!=1 {return Err(format!("Route completion failed: {}",replay.stop));}
                        decisions.push(skip);trial=replay.state;
                    }
                    let reply=native_reply(&trial,human);
                    let mut setup_metrics=ftag_editor::simulation_metrics::between(&state,&trial)?;
                    for (side,xp) in ftag_editor::simulation_metrics::positional_xp_gains(&state.contact_context,&trial.contact_context).into_iter().enumerate() {
                        setup_metrics[state.sides[side] as usize].positional_xp=xp;
                    }
                    let rngs=|s:&State|serde_json::to_vec(&(&s.draw_snapshot,&s.contact_context.campaign_generator,
                        s.native_ai_snapshot.as_ref().map(|ai|&ai.generator))).map_err(|e|e.to_string());
                    let setup_rng_unchanged=rngs(&state)?==rngs(&trial)?;
                    let continuation=if finish {Some(simulation::run(&trial,&rules)?)}else{None};
                    Ok(serde_json::json!({"known":true,"decisions":decisions,"native_reply":reply,
                        "setup_metrics":setup_metrics,"setup_rng_unchanged":setup_rng_unchanged,
                        "setup_clock_unchanged":state.contact_context.game.duration==trial.contact_context.game.duration,
                        "continuation":continuation}))
                })();
                route_rows.push(match evaluated {Ok(mut value)=>{value["label"]=route.label.into();value},
                    Err(error)=>serde_json::json!({"label":route.label,"known":false,"error":error})});
            }
            if fingerprint(&state)?!=before {return Err("Corner comparisons mutated the original checkpoint".into());}
            println!("{}",serde_json::json!({"prefix_operations":prefix,"state":state,"strategy":strategy,
                "baseline_decision":FirstDecision::from_step(&baseline.events[0].step)?,
                "baseline_native_reply":native_reply(&baseline.state,human),"rows":rows,"route_rows":route_rows,
                "baseline_continuation":if finish {Some(simulation::run(&baseline.state,&rules)?)}else{None},"checkpoint_unchanged":true,
                "scope":"Portable simulated checkpoint with private caches retained in-process; actual native AI and supplied RNG. Local human forecast counters exclude discarded native reply work; no total-budget, full-match gain or native UI parity claim."}));
            return Ok(());
        }
        let one=simulation::run(&state,&Rules{max_decisions:1,..rules.clone()})?;
        if one.events.len()!=1 {return Err(format!("Expected one prefix operation: {}",one.stop));}
        state=one.state;
    }
    Err("No human defensive corner in this complete prefix".into())
}
