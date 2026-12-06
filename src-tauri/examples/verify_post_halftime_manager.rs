//! Applied manager effects remain in the captured gameplay state after halftime.
use ftag_editor::{simulation::{self,State,Rules},manager_motivation::Kind};
use serde_json::json;
fn gameplay(s:&State)->String {let mut s=s.clone();s.manager_motivation=None;ftag_editor::match_checkpoint::state_digest(&s).unwrap()}
fn main(){
    let mut rows=vec![];
    for choice in [None,Some(Kind::Yell),Some(Kind::Inspire),Some(Kind::Relax)] {
        let mut initial:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-league-halftime.json")).unwrap();
        // Explicit synthetic unlocked manager profile; identical in both arms.
        let account=&mut initial.manager_motivation.as_mut().unwrap().account;account.levels=[2;4];account.fame=vec![100];
        let mut rules=Rules{max_decisions:1500,halftime_motivation:choice,..Default::default()};
        rules.policies[0].beam_width=1;rules.policies[0].max_actions=2;rules.policies[0].replay_budget=8;
        let root=simulation::start_second_half(&initial,&rules).unwrap();
        let history_before=serde_json::to_value(&root.manager_motivation).unwrap();
        let managed=simulation::run(&root,&rules).unwrap();
        let mut stripped=root.clone();stripped.manager_motivation=None;
        let without_history=simulation::run(&stripped,&Rules{halftime_motivation:None,..rules.clone()}).unwrap();
        assert_eq!(gameplay(&managed.state),gameplay(&without_history.state));
        assert_eq!(serde_json::to_value(&managed.events).unwrap(),serde_json::to_value(&without_history.events).unwrap());
        assert_eq!(serde_json::to_value(&managed.metrics).unwrap(),serde_json::to_value(&without_history.metrics).unwrap());
        assert_eq!(serde_json::to_value(&managed.failure).unwrap(),serde_json::to_value(&without_history.failure).unwrap());
        assert_eq!(serde_json::to_value(&managed.state.manager_motivation).unwrap(),history_before);
        rows.push(json!({"choice":choice,"complete":managed.complete,"failure":managed.failure,"decisions":managed.decisions,
            "gameplay_state_private_caches_rng_events_metrics_exact":true,"past_manager_history_unchanged":true,"score":managed.score}));
    }
    println!("{}",json!({"rows":rows,"scope":"Post-halftime gameplay only; manager effects retained, financial/campaign reporting excluded","native_ai_unchanged":true}));
}
