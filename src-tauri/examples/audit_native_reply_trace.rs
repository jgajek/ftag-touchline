//! Offline action-by-action parity diagnostic. Never accesses the game process.
use ftag_editor::{discipline::Captured, draw_forecast::Snapshot, native_ai,
    native_ai_adapter, native_ai_controller, native_ai_runtime::{Command, Operation, Resets},
    play_calculator::Scene};
use std::io::{self, Read};
#[derive(serde::Serialize, serde::Deserialize)]
struct Input { scene: Scene, draw_snapshot: Snapshot, contact_context: Captured,
    native_ai_snapshot: native_ai::Snapshot }
fn main() -> Result<(), String> {
    let prefix = std::env::args().nth(1).ok_or("audit_native_reply_trace PREFIX < BEFORE_JSON")?;
    if !prefix.chars().all(|c| c.is_ascii_alphanumeric() || c=='-' || c=='_') {
        return Err("Invalid audit prefix".into());
    }
    let write = |suffix: &str, value: &serde_json::Value| -> Result<(), String> {
        std::fs::write(format!("test-output/{prefix}-{suffix}.json"), serde_json::to_vec(value).unwrap())
            .map_err(|e|e.to_string())
    };
    let mut input = String::new(); io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let mut state: Input = serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let side = state.contact_context.active_team();
    let (s,d,c,step) = native_ai_adapter::replay(&state.scene,&state.draw_snapshot,
        &state.contact_context,side,&Operation::EndTurn)?;
    step.native_logic.apply(&mut state.native_ai_snapshot);
    Resets {state:true,memory:false}.apply(&mut state.native_ai_snapshot);
    state.scene=s;state.draw_snapshot=d;state.contact_context=c;
    write("after-human-end",&serde_json::to_value(&state).unwrap())?;
    let npc = 1-side;
    let mut log = Vec::new();
    for index in 0..32 {
        if state.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated)
            || state.contact_context.active_team()!=npc { break; }
        let mut audits = Vec::new();
        for _ in 0..64 {
            if state.native_ai_snapshot.teams[npc as usize].armed { break; }
            let advanced=native_ai_controller::advance_audited(&state.scene,&state.contact_context,npc,&state.native_ai_snapshot)?;
            audits.extend(advanced.audit);
            state.native_ai_snapshot=advanced.snapshot;
        }
        let team=&state.native_ai_snapshot.teams[npc as usize];
        if !team.armed { return Err("Native diagnostic remained unarmed".into()); }
        let operation=match team.action.as_ref().and_then(|a|a.commands.first()) {
            None if team.action.is_none()=>Operation::EndTurn,
            Some(Command::Play {native_id,origin,target,via})=>Operation::Play {
                native_id:native_id.clone(),origin:*origin,target:*target,via:*via},
            _=>return Err("Trace diagnostic requires a normal-play command".into()),
        };
        write(&format!("{index}-selected"),&serde_json::to_value(&state).unwrap())?;
        let (s,d,c,step)=native_ai_adapter::replay(&state.scene,&state.draw_snapshot,&state.contact_context,npc,&operation)?;
        step.native_logic.apply(&mut state.native_ai_snapshot);
        let team=&mut state.native_ai_snapshot.teams[npc as usize];
        if team.armed {
            if let Some(action)=&mut team.action {
                action.commands.remove(0);
                team.sequence_length=Some(action.commands.len());
                team.armed=!action.commands.is_empty();
            }
        }
        state.scene=s;state.draw_snapshot=d;state.contact_context=c;
        write(&format!("{index}-after"),&serde_json::to_value(&state).unwrap())?;
        log.push(serde_json::json!({"index":index,"operation":operation,"step":step,"selection_audit":audits}));
    }
    write("log",&serde_json::to_value(&log).unwrap())?;
    println!("{}",serde_json::to_string(&state).unwrap());
    Ok(())
}
