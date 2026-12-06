//! Offline eligibility benchmark; no match, save or live process is changed.
use ftag_editor::{discipline::Captured,substitution_decisions};
use serde::Deserialize;
use std::io::{self,Read};
#[derive(Deserialize)]struct Input {context:Captured,team:u8,repetitions:usize}
fn main()->Result<(),String>{
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    if !(1..=100000).contains(&v.repetitions){return Err("Invalid eligibility repetitions".into());}
    let before=serde_json::to_vec(&v.context).map_err(|e|e.to_string())?;
    let mut result=substitution_decisions::choices(&v.context,v.team);
    for _ in 1..v.repetitions {result=substitution_decisions::choices(&v.context,v.team);}
    if before!=serde_json::to_vec(&v.context).map_err(|e|e.to_string())? {return Err("Eligibility mutated capture".into());}
    println!("{}",serde_json::json!({"result":result,"input_unchanged":true}));Ok(())
}
