//! Independent full-game driver: every human choice passes through live advice.
use ftag_editor::{match_policy::{self,Policy,Clubs},simulation::{self,Rules,State},simulation_adversarial::Strategy};
use std::io::{self,Read};
fn fingerprint(s:&State)->Vec<u8> {
    let private:Vec<_>=s.contact_context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(s,private)).unwrap()
}
fn effects(events:&[simulation::Event])->Vec<u8> {
    let private:Vec<_>=events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect();
    serde_json::to_vec(&(events,private)).unwrap()
}
fn opportunity(state:&State,team:u8,earliest:f32,below:f32,gain:f32)->Result<bool,String> {
    let c=&state.contact_context;
    match c.manual_changes_allowed {Some(true)=>(),Some(false)=>return Ok(false),None=>return Err("Missing manager access".into())}
    let clock=c.turn_state.as_ref().ok_or("Missing clock")?;
    if c.game.duration+clock.duration_base<earliest || ftag_editor::substitution_decisions::saved_only(c)? {return Ok(false);}
    let roster=c.restarts[team as usize].roster.as_ref().ok_or("Missing human roster")?;
    if roster.active.iter().any(|m|m.injured) {return Ok(false);}
    for choice in ftag_editor::substitution_decisions::choices(c,team)? {
        let outgoing=roster.active.iter().find(|m|m.manage_id as usize==choice.outgoing).ok_or("Missing outgoing")?;
        if outgoing.energy>=below || state.scene.players.iter().find(|p|p.id==outgoing.field_id).is_none_or(|p|p.goalkeeper.unwrap_or(matches!(p.class.as_str(),"G"|"GK"))) {continue;}
        let fields=match &roster.players[choice.incoming] {ftag_editor::roster::Value::Object(v)|ftag_editor::roster::Value::Table(v)=>v,_=>return Err("Missing bench fields".into())};
        let energy=fields.iter().find_map(|(k,v)|if k=="energy" {if let ftag_editor::roster::Value::Number(n)=v {Some(*n as f32)}else{None}}else{None}).ok_or("Missing bench energy")?;
        if !energy.is_finite() {return Err("Nonfinite bench energy".into());}
        if energy - outgoing.energy>=gain {return Ok(true);}
    }
    Ok(false)
}
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let input:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(input["state"].clone()).map_err(|e|e.to_string())?;
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let strategy:Strategy=serde_json::from_value(input["strategy"].clone()).map_err(|e|e.to_string())?;
    let policy:Policy=serde_json::from_value(input["strategy"].clone()).map_err(|e|e.to_string())?;
    let prepared=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let reference=simulation::run(&prepared,&rules)?;
    if !reference.complete {return Err(format!("Reference game incomplete: {}",reference.stop));}
    let human=prepared.sides.iter().position(|c|*c==0).unwrap();
    let text=|side:usize,key:&str|prepared.contact_context.restarts[side].roster.as_ref().unwrap().team_fields.iter()
        .find(|(k,_)|k==key).and_then(|(_,v)|if let ftag_editor::roster::Value::Text(s)=v {Some(s.as_str())}else{None}).unwrap().to_string();
    let clubs=Clubs {human:text(human,"name"),opponent:text(1-human,"name"),
        human_country:Some(text(human,"country")),opponent_country:Some(text(1-human,"country"))};
    let mut state=prepared.clone();let mut events=vec![];let mut replays=0;let mut rows=vec![];let mut samples=vec![];
    let mut eligibility=[false;2];let mut first_eligible=vec![];
    let mut samples_seen=std::collections::BTreeSet::new();let mut changed_health=0;let mut positional_xp=[0.;2];
    for _ in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().unwrap();
        if clock.terminated {
            if clock.period==1 {state=simulation::start_second_half(&state,&rules)?;}else{break;}
        }
        let c=&state.contact_context;let clock=c.turn_state.as_ref().unwrap();
        let active=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
        let is_human=state.sides[active as usize]==0;
        if is_human {
            for (i,(earliest,below,gain)) in [(60.,65.,10.),(75.,50.,15.)].into_iter().enumerate() {
                if !eligibility[i] && opportunity(&state,active,earliest,below,gain)? {
                    eligibility[i]=true;first_eligible.push(serde_json::json!({"index":i,"minute":c.game.duration+clock.duration_base,"score":simulation::score(&state),"state":state}));
                }
            }
        }
        let advice=if is_human {
            let before=serde_json::to_value(&state).unwrap();let ai=state.native_ai_snapshot.as_ref().unwrap();
            let a=match_policy::evaluate(&state.scene,&state.draw_snapshot,c,&policy,&clubs,ai,state.zero_time_passes<2)?;
            let warm=match_policy::evaluate(&state.scene,&state.draw_snapshot,c,&policy,&clubs,ai,state.zero_time_passes<2)?;
            let normalize=|value:&match_policy::Advice|{let mut v=serde_json::to_value(value).unwrap();v.as_object_mut().unwrap().remove("cache_hit");v.as_object_mut().unwrap().remove("elapsed_ms");v};
            if !warm.cache_hit || normalize(&a)!=normalize(&warm) || serde_json::to_value(&state).unwrap()!=before {
                return Err("Live policy cache or input isolation differs".into());
            }
            let step=&a.lines[0].steps[0];let mut tags=vec![format!("period{}",clock.period),format!("action:{}",step.action)];
            if let Some(phase)=&a.initial_phase {tags.push(format!("phase:{phase}"));}
            if state.zero_time_passes>=2 {tags.push("cycle_guard".into());}
            if policy.policy.native_health_review {
                let mut ordinary=policy.clone();ordinary.policy.native_health_review=false;
                let b=match_policy::evaluate(&state.scene,&state.draw_snapshot,c,&ordinary,&clubs,ai,state.zero_time_passes<2)?;
                if serde_json::to_value(&b.lines[0].steps[0]).unwrap()!=serde_json::to_value(step).unwrap() {
                    changed_health+=1;tags.push("health_changed_choice".into());
                }
            }
            let novel:Vec<_>=tags.into_iter().filter(|t|samples_seen.insert(t.clone())).collect();
            if !novel.is_empty() {samples.push(serde_json::json!({"tags":novel,"request":{
                "scene":state.scene,"snapshot":state.draw_snapshot,"context":c,"plan":policy,"clubs":clubs,
                "native_ai_snapshot":ai,"allow_end_turn":state.zero_time_passes<2},"advice":a}));}
            Some(a)
        }else{None};
        let one=simulation::run(&state,&Rules {max_decisions:1,..rules.clone()})?;
        if one.events.len()!=1 {return Err(format!("No single operation: {}",one.stop));}
        if let Some(a)=advice {
            if serde_json::to_value(&a.lines[0].steps[0]).unwrap()!=serde_json::to_value(&one.events[0].step).unwrap()
                || a.replays!=one.replays {return Err("Live next decision differs from simulation".into());}
            use sha2::{Digest,Sha256};
            let state_key=format!("{:x}",Sha256::digest(serde_json::to_vec(&(&state.scene,&state.draw_snapshot,c,&state.native_ai_snapshot)).unwrap()));
            rows.push(serde_json::json!({"period":clock.period,"minute":c.game.duration+clock.duration_base,
                "allow_end_turn":state.zero_time_passes<2,"state_key":state_key,
                "action":one.events[0].step.action,"replays":a.replays,"cache_exact":true,"next_decision_exact":true}));
        }
        for (side,xp) in ftag_editor::simulation_metrics::positional_xp_gains(c,&one.state.contact_context).into_iter().enumerate() {
            positional_xp[state.sides[side] as usize]+=xp;
        }
        replays+=one.replays;events.extend(one.events);state=one.state;
    }
    // Shared fixture completion handles native PK order, targets and once-only
    // XP; live penalty advice already has its own captured-RNG UI.
    let ending=simulation::run(&state,&rules)?;replays+=ending.replays;state=ending.state;
    if !ending.complete {return Err(format!("Stepped game incomplete: {}",ending.stop));}
    let mut metrics=ftag_editor::simulation_metrics::between(&prepared,&state)?;
    for (club,xp) in positional_xp.into_iter().enumerate() {metrics[club].positional_xp+=xp;}
    for (club,xp) in ftag_editor::cup_match::new_xp(&prepared,&state).into_iter().enumerate() {metrics[club].positional_xp+=xp;}
    if fingerprint(&state)!=fingerprint(&reference.state)
        ||effects(&events)!=effects(&reference.events)
        ||serde_json::to_value(&metrics).unwrap()!=serde_json::to_value(&reference.metrics).unwrap()||replays!=reference.replays {
        return Err("Whole-game policy continuation/state/RNG/metrics differs".into());
    }
    println!("{}",serde_json::json!({"late_rest_opportunities":eligibility,"first_eligible":first_eligible,"human_decisions":rows.len(),"rows":rows,"samples":samples,
        "changed_health_decisions":changed_health,"score":reference.score,"cup_result":reference.cup_result,
        "metrics":metrics,"full_state_rng_events_metrics_exact":true,"private_player_caches_and_step_effects_exact":true,"replays":replays,
        "scope":"Portable gameplay checkpoints, not a new observation of the native UI; exact simulator policy and supplied RNG"}));
    Ok(())
}
