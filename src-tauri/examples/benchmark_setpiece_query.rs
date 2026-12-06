//! Read-only repeated query timing harness; no preparation or result cache.
use ftag_editor::simulation::{self,Rules,State};
use sha2::{Digest,Sha256};
use std::io::{self,Read};
fn main()->Result<(),String> {
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let value:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let state:State=serde_json::from_value(value["state"].clone()).map_err(|e|e.to_string())?;
    let rules:Rules=serde_json::from_value(value["rules"].clone()).map_err(|e|e.to_string())?;
    let iterations=value["iterations"].as_u64().ok_or("Choose an iteration count")?;
    if !(1..=1000).contains(&iterations) || rules.max_decisions!=1 {return Err("Use 1–1000 isolated single-decision runs".into());}
    let mut expected=None;let mut replays=0;
    for _ in 0..iterations {
        let report=simulation::run(&state,&rules)?;
        if report.failure.is_some() || report.events.len()!=1 {return Err("Query did not produce one normal operation".into());}
        replays+=report.replays;
        let digest=format!("{:x}",Sha256::digest(serde_json::to_vec(&report).map_err(|e|e.to_string())?));
        if expected.as_ref().is_some_and(|old|*old!=digest) {return Err("Repeated input changed its complete report".into());}
        expected=Some(digest);
    }
    println!("{}",serde_json::json!({"iterations":iterations,"full_report_sha256":expected,"replays":replays}));
    Ok(())
}
