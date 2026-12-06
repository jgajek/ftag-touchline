//! Real-save, in-memory penalty history regressions. No process/file writes.
use ftag_editor::{editor::Session,format,roster::Value,simulation_save};
use std::{collections::BTreeMap,path::PathBuf};
fn main()->Result<(),String> {
    let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);
    let session=Session::open(path)?;let original=session.save.bytes.clone();let s=&session.save;
    let club=s.follow(session.team)?;
    let peer=simulation_save::clubs(&session)?.into_iter().find(|c|s.follow(c.id).is_ok_and(|id|id!=club)).ok_or("No peer")?.id;
    let record=s.follow(s.field(*s.roots.get("campaign").ok_or("Missing campaign")?,"penalti_stat")?)?;
    let format::Value::Packed(schema,_)=s.value(record)? else{return Err("Expected packed native history fixture".into());};
    let keys=s.schemas[*schema as usize].keys.clone();assert_eq!(keys.len(),7);
    let initial=simulation_save::campaign_penalty_statistics(&session,club)?.ok_or("Missing native history")?;
    assert!(simulation_save::campaign_penalty_statistics(&session,peer)?.is_none());
    let fields=match &initial {Value::Table(v)=>v,_=>return Err("Packed history lost table identity".into())};
    assert!(fields.iter().all(|(_,v)|matches!(v,Value::Null)));
    let mut checked=2;
    for index in 0..keys.len() {
        for values in [vec![0.,1.,2.,3.,4.,5.],vec![2.,0.,8.,0.,3.,1.]] {
            let mut body=vec![];
            for field in 0..keys.len() {
                if field==index {body.push(4);body.extend_from_slice(&(values.len() as u32).to_le_bytes());
                    for value in &values {body.extend_from_slice(&f32::to_le_bytes(*value));}}
                else{body.push(0);}
            }
            let mut bytes=vec![7];format::compact(*schema as usize,&mut bytes);
            format::compact(body.len(),&mut bytes);bytes.extend(body);
            let modified=Session::from_bytes(session.path.clone(),s.rebuild(&BTreeMap::from([(record,bytes)]),&[])?)?;
            let actual=simulation_save::campaign_penalty_statistics(&modified,club)?.unwrap();
            let mut expected=fields.clone();expected[index].1=Value::Vector(values);
            assert_eq!(serde_json::to_string(&actual).unwrap(),serde_json::to_string(&Value::Table(expected)).unwrap());
            assert!(simulation_save::campaign_penalty_statistics(&modified,peer)?.is_none());checked+=1;
        }
    }
    // Null remains absent. A noncollection is rejected for its owner without
    // corrupting another club's independent startup or the original bytes.
    for (bytes,absent) in [(vec![0],true),(format::number_value(1.),false)] {
        let modified=Session::from_bytes(session.path.clone(),s.rebuild(&BTreeMap::from([(record,bytes)]),&[])?)?;
        let value=simulation_save::campaign_penalty_statistics(&modified,club);
        if absent {assert!(value?.is_none());}else{assert!(value.is_err());}
        assert!(simulation_save::campaign_penalty_statistics(&modified,peer)?.is_none());checked+=1;
    }
    for values in [vec![0.;5],vec![-1.,0.,0.,0.,0.,0.],vec![f32::NAN,0.,0.,0.,0.,0.]] {
        let mut body=vec![4];body.extend_from_slice(&(values.len() as u32).to_le_bytes());
        for value in values {body.extend_from_slice(&value.to_le_bytes());}
        body.extend(vec![0;keys.len()-1]);
        let mut bytes=vec![7];format::compact(*schema as usize,&mut bytes);
        format::compact(body.len(),&mut bytes);bytes.extend(body);
        let modified=Session::from_bytes(session.path.clone(),s.rebuild(&BTreeMap::from([(record,bytes)]),&[])?)?;
        assert!(simulation_save::campaign_penalty_statistics(&modified,club).is_err());checked+=1;
    }
    let vector=vec![1.,3.,0.,0.,2.,1.];
    let bytes=format::map_value(&[s.records.len() as u32],&[keys[0].clone()]);
    let modified=Session::from_bytes(session.path.clone(),s.rebuild(&BTreeMap::from([(record,bytes)]),&[format::vector_value(&vector)])?)?;
    let expected=Value::Object(vec![(keys[0].clone(),Value::Vector(vector))]);
    assert_eq!(serde_json::to_string(&simulation_save::campaign_penalty_statistics(&modified,club)?.unwrap()).unwrap(),serde_json::to_string(&expected).unwrap());checked+=1;
    assert_eq!(std::fs::read(&session.path).map_err(|e|e.to_string())?,original);
    println!("{}",serde_json::json!({"cases":checked,"packed_fields":7,"nonzero_vectors_preserved":true,
        "club_ownership_exact":true,"source_save_unchanged":true}));Ok(())
}
