//! Independently replay conditional search budgets through the advisor API.
use ftag_editor::{simulation::{self,State,Rules,FirstDecision},simulation_adversarial::Strategy,
    simulation_metrics,match_policy};
use serde::Deserialize;
use std::io::{self,Read};
#[derive(Clone,Copy,Deserialize)]
#[serde(rename_all="snake_case")]
enum Condition {Trailing,NotAhead}
impl Condition {fn active(self,score:[f32;2])->bool {match self {Self::Trailing=>score[0]<score[1],Self::NotAhead=>score[0]<=score[1]}}}
#[derive(Deserialize)]
struct Schedule {after_minute:u8,when:Condition,beam_width:usize,max_actions:usize,replay_budget:usize}
fn fingerprint(s:&State)->Result<Vec<u8>,String> {
    let caches:Vec<_>=s.contact_context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(s,caches)).map_err(|e|e.to_string())
}
fn event_fingerprint(r:&simulation::Report)->Result<Vec<u8>,String> {
    let private:Vec<_>=r.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect();
    serde_json::to_vec(&(&r.events,private)).map_err(|e|e.to_string())
}
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let v:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
    let strategy:Strategy=serde_json::from_value(v["strategy"].clone()).map_err(|e|e.to_string())?;
    let schedule:Schedule=serde_json::from_value(v["schedule"].clone()).map_err(|e|e.to_string())?;
    if schedule.after_minute!=60 || (schedule.beam_width,schedule.max_actions,schedule.replay_budget)!=(3,5,128) {return Err("Use a frozen drawing/trailing schedule".into());}
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let initial=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let before=fingerprint(&initial)?;
    let club=|side:usize,key:&str|->Result<String,String>{initial.contact_context.restarts[side].roster.as_ref()
        .and_then(|r|r.team_fields.iter().find(|(k,_)|k==key))
        .and_then(|(_,v)|if let ftag_editor::roster::Value::Text(s)=v {Some(s.as_str())}else{None})
        .map(str::to_string).ok_or_else(||format!("Missing club {key}"))};
    let h=initial.sides.iter().position(|&s|s==0).ok_or("Missing human side")?;
    let clubs=match_policy::Clubs{human:club(h,"name")?,opponent:club(1-h,"name")?,
        human_country:Some(club(h,"country")?),opponent_country:Some(club(1-h,"country")?)};
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let mut state=initial.clone();let mut xp=[0.;2];let mut events=vec![];let mut replays=0;let mut decisions=0;
    let mut human_decisions=0;let mut active_decisions=0;let mut rows=vec![];
    for _ in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().ok_or("Missing clock")?;
        if clock.terminated && clock.period==1 {state=simulation::start_second_half(&state,&rules)?;}
        let clock=state.contact_context.turn_state.as_ref().unwrap();let finishing=clock.terminated && clock.period>=2;
        let minute=state.contact_context.game.duration+clock.duration_base;let score=simulation::score(&state);
        let active=state.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
            .map_or_else(||state.contact_context.active_team(),|p|p.active_team);
        let human=state.sides[active as usize]==0 && !finishing;
        let enabled=minute>=schedule.after_minute as f32 && schedule.when.active(score);
        let mut next_rules=rules.clone();if enabled {next_rules.policies[0].beam_width=schedule.beam_width;next_rules.policies[0].max_actions=schedule.max_actions;next_rules.policies[0].replay_budget=schedule.replay_budget;}
        next_rules.max_decisions=if finishing {rules.max_decisions.saturating_sub(decisions).max(1)}else{1};
        let mut out=if human {
            let plan=match_policy::Policy{label:strategy.label.clone(),policy:next_rules.policies[0].clone(),
                objectives:strategy.objectives,management:strategy.management};
            let ai=state.native_ai_snapshot.as_ref().ok_or("Missing native AI")?;
            let advice=match_policy::evaluate(&state.scene,&state.draw_snapshot,&state.contact_context,&plan,&clubs,ai,state.zero_time_passes<2)?;
            if advice.priority!=plan.policy.effective(&state.contact_context,active)?.priority {return Err("Advisor returned wrong effective priority".into());}
            let step=advice.lines.first().and_then(|l|l.steps.first()).ok_or("Advisor returned no decision")?;
            let choice=FirstDecision::from_step(step)?;
            let replay=simulation::run_with_first_decision(&state,&next_rules,&choice)?;
            let direct=simulation::run(&state,&next_rules)?;
            if fingerprint(&replay.state)?!=fingerprint(&direct.state)? || event_fingerprint(&replay)?!=event_fingerprint(&direct)?
                || serde_json::to_vec(&replay.metrics).unwrap()!=serde_json::to_vec(&direct.metrics).unwrap() {
                return Err(format!("Advisor/full-match mismatch at human decision {human_decisions}"));
            }
            if enabled {active_decisions+=1;}
            rows.push(serde_json::json!({"minute":minute,"score":score,"physical_team":active,
                "priority":advice.priority,"conditional_rule_active":enabled,"choice":choice,
                "full_state_rng_private_caches_events_metrics_exact":true}));
            human_decisions+=1;
            // Retain the real full-search cost; the replay only verifies the choice.
            direct
        }else{simulation::run(&state,&next_rules)?};
        for club in 0..2 {xp[club]+=out.metrics[club].positional_xp;}
        replays+=out.replays;decisions+=out.decisions;let empty=out.events.is_empty();events.append(&mut out.events);
        if out.complete || out.failure.is_some() || finishing || empty || decisions>=rules.max_decisions {
            out.metrics=simulation_metrics::between(&initial,&out.state)?;
            for club in 0..2 {out.metrics[club].positional_xp=xp[club];}
            out.events=events;out.replays=replays;out.decisions=decisions;
            if fingerprint(&initial)?!=before {return Err("Live advisor mutated the kickoff".into());}
            println!("{}",serde_json::json!({"report":out,"rows":rows,"human_decisions":human_decisions,
                "active_human_decisions":active_decisions,"original_kickoff_unchanged":true,
                "full_state_rng_private_caches_events_metrics_exact":true,"automatic_tactics_supported_by_app":false}));
            return Ok(());
        }
        state=out.state;
    }
    Err("Conditional live verification exceeded full-match limits".into())
}
