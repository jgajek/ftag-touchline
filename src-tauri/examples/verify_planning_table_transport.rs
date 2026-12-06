//! Equal GameData payloads with different native schema provenance must not
//! share preparation cache identity. The source save remains read-only.
use ftag_editor::{editor::Session,planning_capture::Snapshot,planning_preparation,roster::Value};
use std::{io::{self,Read},path::PathBuf};
fn objects(value:&mut Value) {
    match value {
        Value::Table(rows)|Value::Object(rows)=>{
            for (_,v) in rows.iter_mut(){objects(v);}
            let rows=std::mem::take(rows);*value=Value::Object(rows);
        },_=>{},
    }
}
fn main()->Result<(),String> {
    let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);
    let original=Session::open(path)?;let source=original.save.bytes.clone();let fingerprint=original.fingerprint.clone();
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let observed:Snapshot=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let typed=planning_preparation::bind(&original,&observed)?;
    let mut plain=observed.clone();for team in &mut plain.teams {objects(team);}
    if let Some(manager)=&mut plain.manager {objects(manager);}
    let plain=planning_preparation::bind(&original,&plain)?;
    assert_eq!(typed.session.save.bytes,plain.session.save.bytes);
    assert_ne!(typed.session.fingerprint,plain.session.fingerprint);
    let reloaded=Session::from_bytes(typed.session.path.clone(),typed.session.save.bytes.clone())?;
    assert_eq!(plain.session.fingerprint,reloaded.fingerprint);
    let repeated=planning_preparation::bind(&original,&observed)?;
    assert_eq!(repeated.session.fingerprint,typed.session.fingerprint);
    assert_eq!(original.save.bytes,source);assert_eq!(original.fingerprint,fingerprint);
    assert_eq!(std::fs::read(&original.path).map_err(|e|e.to_string())?,source);
    println!("{}",serde_json::json!({"equal_payloads":true,"typed_cache_identity_distinct":true,
        "repeat_binding_identity_stable":true,"schema_provenance_not_persisted_to_save_bytes":true,
        "source_save_and_session_unchanged":true}));Ok(())
}
