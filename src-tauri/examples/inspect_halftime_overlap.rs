//! Isolate a completed first-half checkpoint from all subsequent move selection.
use ftag_editor::{simulation::{self,State,Rules},simulation_adversarial::Strategy,match_checkpoint};
use serde::Deserialize;
use std::{collections::BTreeMap,io::{self,Read}};
#[derive(Deserialize)]
struct Input {state:State,strategy:Strategy,expected_after:State}
fn overlaps(s:&State)->serde_json::Value {
 let mut tiles=BTreeMap::<[i32;2],Vec<serde_json::Value>>::new();
 for p in &s.scene.players {if !p.wall {tiles.entry([p.x,p.y]).or_default().push(serde_json::json!({"id":p.id,"name":p.name,"team":p.team,"class":p.class}));}}
 serde_json::json!(tiles.into_iter().filter(|(_,players)|players.len()>1).map(|(tile,players)|serde_json::json!({"tile":tile,"players":players})).collect::<Vec<_>>())
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let before=match_checkpoint::state_digest(&v.state)?;let mut rules=Rules::default();v.strategy.configure_rules(&mut rules);
 let after=simulation::start_second_half(&v.state,&rules)?;
 let after_digest=match_checkpoint::state_digest(&after)?;let expected_digest=match_checkpoint::state_digest(&v.expected_after)?;
 if before!=match_checkpoint::state_digest(&v.state)? {return Err("Interval diagnostic mutated source".into());}
 println!("{}",serde_json::json!({"before_digest":before,"after_digest":after_digest,"expected_digest":expected_digest,
  "matches_failed_full_game_state":after_digest==expected_digest,"before_overlaps":overlaps(&v.state),"after_overlaps":overlaps(&after),"after":after,"source_unchanged":true}));Ok(())
}
