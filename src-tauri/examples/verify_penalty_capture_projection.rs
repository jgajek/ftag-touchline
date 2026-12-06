//! Check retained native penalty evidence through the current ownership and
//! recommendation paths. This never reads or modifies the running game.
use ftag_editor::{discipline::Captured,draw_forecast::Snapshot,play_calculator::Scene,penalty_advice};
use serde::Deserialize;
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {scene:Scene,draw_snapshot:Snapshot,contact_context:Captured,penalty_readout:penalty_advice::State}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let original=serde_json::to_vec(&(&input.scene,&input.draw_snapshot,&input.contact_context,&input.penalty_readout)).unwrap();
    let owner=input.contact_context.retained_ball_owner().ok_or("Missing native retained ball owner")?;
    let taker=input.penalty_readout.taker;assert_ne!(owner,taker);
    assert_eq!(input.scene.ball,taker); // The old recording's scene projection.
    let phase=input.contact_context.restarts.iter().find_map(|r|r.phase.as_ref()).ok_or("Missing penalty phase")?;
    assert_eq!(phase.penalty.as_ref().ok_or("Missing penalty participants")?.taker,taker);
    let recorded=penalty_advice::recommend(&input.scene,&input.draw_snapshot,&input.penalty_readout)?;
    let mut current=input.scene.clone();current.ball=owner;current.actor=owner;
    let projected=penalty_advice::recommend(&current,&input.draw_snapshot,&input.penalty_readout)?;
    assert_eq!(serde_json::to_vec(&recorded).unwrap(),serde_json::to_vec(&projected).unwrap());
    // A different stored keeper cell is an earlier panel selection, rather
    // than a forecast of the new defender choice. It cannot bias the advice.
    let mut old_cell=input.penalty_readout.clone();old_cell.keeper_cell=None;
    let without_cached=penalty_advice::recommend(&current,&input.draw_snapshot,&old_cell)?;
    assert_eq!(serde_json::to_vec(&projected).unwrap(),serde_json::to_vec(&without_cached).unwrap());
    assert_eq!(original,serde_json::to_vec(&(&input.scene,&input.draw_snapshot,&input.contact_context,&input.penalty_readout)).unwrap());
    assert_eq!(projected.ai_source,"Captured shooting target");assert!(projected.ai_raw.is_empty());
    println!("{}",serde_json::json!({"retained_ball_owner":owner,"penalty_taker":taker,
        "recorded_scene_ball":input.scene.ball,"current_reader_scene_ball":current.ball,
        "same_advice_and_rng_for_both_projections":true,"previous_keeper_cell_does_not_bias_advice":true,
        "source_inputs_unchanged":true,"advice":projected}));Ok(())
}
