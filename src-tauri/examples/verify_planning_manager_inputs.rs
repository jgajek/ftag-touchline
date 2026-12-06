//! Real-save overlay regression; never writes the save or the running game.
use ftag_editor::{editor::Session,planning_capture::Snapshot,planning_preparation::bind,
    manager_account,roster::Value};
use std::{io::{self,Read},path::PathBuf};
fn put(v:&mut Value,key:&str,value:Value) {
    let entries=match v {Value::Object(v)|Value::Table(v)=>v,_=>panic!("Expected collection")};
    if let Some((_,v))=entries.iter_mut().find(|(k,_)|k==key) {*v=value;}else{entries.push((key.into(),value));}
}
fn remove(v:&mut Value,key:&str) {
    match v {Value::Object(v)|Value::Table(v)=>v.retain(|(k,_)|k!=key),_=>panic!("Expected collection")}
}
fn account(s:&Session)->Result<manager_account::CapturedAccount,String> {manager_account::from_save(s,"amateur",false)}
fn main()->Result<(),String> {
    let source=Session::open(PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?))?;
    let original_bytes=source.save.bytes.clone();
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let mut p:Snapshot=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    p.decision_inputs_version=1;
    let manager=p.manager.as_mut().ok_or("Missing manager")?;
    put(manager,"ability",Value::Table(vec![("yell".into(),Value::Number(2.)),("important".into(),Value::Number(3.))]));
    put(manager,"motivating",Value::Object(vec![("important".into(),Value::Number(1.)),("important_nation".into(),Value::Number(2.))]));
    put(manager,"reputation",Value::Vector(vec![21.]));
    let talk=Value::Object(vec![("id".into(),Value::Text("yell".into())),("level".into(),Value::Number(2.))]);
    put(&mut p.teams[0],"motivation",talk.clone());
    let polluted=bind(&source,&p)?.session;
    let captured=account(&polluted)?;
    assert_eq!(captured.account.levels,[2,0,0,3]);assert_eq!(captured.account.important_used,[1.,2.]);
    assert_eq!(captured.account.fame,vec![21]);assert_eq!(captured.current_motivation,Some(talk));
    let mut absent=p.clone();remove(absent.manager.as_mut().unwrap(),"ability");
    remove(absent.manager.as_mut().unwrap(),"motivating");remove(&mut absent.teams[0],"motivation");
    let legacy=Snapshot{decision_inputs_version:0,..absent.clone()};
    let legacy_account=account(&bind(&polluted,&legacy)?.session)?;
    assert_eq!(serde_json::to_vec(&captured) .unwrap(),serde_json::to_vec(&legacy_account).unwrap());
    let cleared=account(&bind(&polluted,&absent)?.session)?;
    assert_eq!(cleared.account.levels,[0;4]);assert_eq!(cleared.account.important_used,[0.;2]);
    assert!(cleared.current_motivation.is_none());
    let mut null=absent.clone();put(null.manager.as_mut().unwrap(),"ability",Value::Null);
    put(null.manager.as_mut().unwrap(),"motivating",Value::Null);put(&mut null.teams[0],"motivation",Value::Null);
    let null_account=account(&bind(&polluted,&null)?.session)?;
    assert_eq!(null_account.account.levels,[0;4]);assert_eq!(null_account.account.important_used,[0.;2]);
    assert_eq!(null_account.current_motivation,Some(Value::Null));
    assert_ne!(absent.virtual_binding_bytes()?,null.virtual_binding_bytes()?);
    let token=p.virtual_binding_bytes()?;
    let mut registry=ftag_editor::planning_advisor::Registry::default();
    let capture=registry.capture(&source,&p)?;assert!(capture.manager_inputs_observed);
    registry.validate(&source,&p,&capture.capture)?;
    for key in ["ability","motivating","reputation"] {
        let mut changed=p.clone();put(changed.manager.as_mut().unwrap(),key,Value::Null);
        assert_ne!(token,changed.virtual_binding_bytes()?);
        assert!(registry.validate(&source,&changed,&capture.capture).is_err());
    }
    let mut changed=p.clone();remove(&mut changed.teams[0],"motivation");assert_ne!(token,changed.virtual_binding_bytes()?);
    assert!(registry.validate(&source,&changed,&capture.capture).is_err());
    let mut idle=p.clone();idle.global_generator=None;assert_eq!(token,idle.virtual_binding_bytes()?);
    registry.validate(&source,&idle,&capture.capture)?;
    let mut unknown=p.clone();unknown.decision_inputs_version=2;assert!(bind(&source,&unknown).is_err());
    assert_eq!(source.save.bytes,original_bytes);
    println!("{}",serde_json::json!({"checks":10,"legacy_omission_preserves_saved_facts":true,
        "observed_absence_clears_stale_facts":true,"explicit_null_is_distinct":true,
        "manager_and_talk_changes_invalidate_binding":true,"idle_rng_ignored_for_virtual_binding":true,
        "source_save_unchanged":true,"native_paid_talk_parity_claimed":false}));
    Ok(())
}
