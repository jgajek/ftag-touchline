//! Sparse observation ledger against independent continuous native-AI matches.
use ftag_editor::{simulation::{self,State,Rules},match_ledger::Ledger,live_fixture::{Club,Date,Raw,Observation},roster::Value};
use serde_json::json;
fn observe(s:&State)->Observation {
    let logical=|club:u8|{
        let side=s.sides.iter().position(|v|*v==club).unwrap();let r=s.contact_context.restarts[side].roster.as_ref().unwrap();
        let field=|key|&r.team_fields.iter().find(|(k,_)|k==key).unwrap().1;
        Club{country:match field("country") {Value::Text(s)=>s.clone(),_=>panic!("country")},id:match field("id") {Value::Number(n)=>*n as u32,_=>panic!("id")}}
    };
    Observation::capture(Raw{competition:"amateur".into(),match_tour:Value::Number(0.),date:Date{year:2027,month:1,day:2},setup:[logical(0),logical(1)],cup:None},&s.contact_context).unwrap()
}
fn main(){
    let mut rows=vec![];
    for offset in [0,17,101] {
        let mut initial:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        for _ in 0..offset {initial.draw_snapshot.generator.random_sequence(&[0u8],&mut vec![]);}
        let mut rules=Rules{max_decisions:1500,..Default::default()};
        rules.policies[0].beam_width=1;rules.policies[0].max_actions=2;rules.policies[0].replay_budget=8;
        let full=simulation::run(&initial,&rules).unwrap();
        let mut state=initial.clone();let mut ledger=Ledger::observe(None,&state,&observe(&state)).unwrap();
        assert!(ledger.readout(&state).unwrap().original_basis_known);
        let mut events=vec![];let mut xp=[0.;2];let mut positions=0;let mut known=0;let mut unknown=0;
        let mut chunk=0;let mut first_unknown=None;
        loop {
            let part=simulation::run(&state,&Rules{max_decisions:if chunk%2==0 {1}else{7},..rules.clone()}).unwrap();
            let decisions=part.decisions;let complete=part.complete;let failed=part.failure.is_some();
            for i in 0..2 {xp[i]+=part.metrics[i].positional_xp;}
            state=part.state;events.extend(part.events);chunk+=1;
            ledger=Ledger::observe(Some(&ledger),&state,&observe(&state)).unwrap();
            let read=ledger.readout(&state).unwrap();positions+=1;
            let mut expected=serde_json::to_value(ftag_editor::simulation_metrics::between(&initial,&state).unwrap()).unwrap();
            if let Some(known_xp)=read.positional_xp {
                known+=1;assert_eq!(known_xp,xp);for i in 0..2 {expected[i]["positional_xp"]=json!(xp[i]);}
            }else {unknown+=1;if first_unknown.is_none(){first_unknown=read.unavailable_reason.clone();}for i in 0..2 {expected[i]["positional_xp"]=serde_json::Value::Null;}}
            assert_eq!(serde_json::to_value(read.metrics.unwrap()).unwrap(),expected);
            if complete || failed || decisions==0 || chunk>1500 {break;}
        }
        assert_eq!(ftag_editor::match_checkpoint::state_digest(&state).unwrap(),ftag_editor::match_checkpoint::state_digest(&full.state).unwrap());
        assert_eq!(serde_json::to_value(events).unwrap(),serde_json::to_value(&full.events).unwrap());
        assert_eq!(xp,full.metrics.each_ref().map(|m|m.positional_xp));
        rows.push(json!({"offset":offset,"complete":full.complete,"failure":full.failure,"positions":positions,"known_xp_positions":known,
            "explicit_unknown_xp_positions":unknown,"first_unknown_reason":first_unknown,"continuous_state_and_events_exact":true,"original_metrics_exact":true,"score":full.score}));
    }
    println!("{}",json!({"rows":rows,"native_ai_unchanged":true,"synthetic_schedule_metadata":true,"native_game_observation":false}));
}
