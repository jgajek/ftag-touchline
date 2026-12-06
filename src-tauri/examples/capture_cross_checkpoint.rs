//! Research-only capture of a portable policy's pre-cross gameplay state.
use ftag_editor::{simulation::{self,Rules,State},simulation_adversarial::Strategy};
use std::io::{self,Read};
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let value:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let initial:State=serde_json::from_value(value["state"].clone()).map_err(|e|e.to_string())?;
    let strategy:Strategy=serde_json::from_value(value["strategy"].clone()).map_err(|e|e.to_string())?;
    let initial=ftag_editor::preparation_advice::human_perspective(&initial)?;
    let mut state=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let mut captures=vec![];
    for _ in 0..rules.max_decisions {
        let clock=state.contact_context.turn_state.as_ref().ok_or("Missing clock")?;
        if clock.terminated {
            if clock.period==1 {state=simulation::start_second_half(&state,&rules)?;}else{break;}
        }
        let before=state.clone();
        let one=simulation::run(&state,&Rules{max_decisions:1,..rules.clone()})?;
        if one.events.len()!=1 {return Err(format!("Expected one operation: {}",one.stop));}
        let event=&one.events[0];
        if event.team==0 && event.step.action=="cross" {
            captures.push(serde_json::json!({"state":before,"strategy":strategy,"event":event,
                "scope":"Portable simulated checkpoint, not an observed native-game capture"}));
        }
        state=one.state;
    }
    println!("{}",serde_json::json!({"crosses":captures}));
    Ok(())
}
