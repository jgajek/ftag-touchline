//! Explicit-stream field initialization, physical orientation and boundary
//! regressions on an immutable real planning/save fixture. No process access.
use ftag_editor::{editor::Session,format,planning_capture::Snapshot,planning_preparation,
    simulation_save as save,simulation_context::{MatchContext,Competition,LeagueFixture},draw_forecast::Generator};
use std::{collections::BTreeMap,io::{self,Read},path::PathBuf};
fn append_field(session:&Session,root:u32,key:&str,values:Vec<Vec<u8>>)->Result<Session,String> {
    let s=&session.save;let root=s.follow(root)?;
    let format::Value::Map(ids,keys)=s.value(root)? else{return Err("Regression fixture root is not a map".into());};
    let mut ids=ids.clone();let mut keys=keys.clone();
    let id=(s.records.len()+values.len()-1) as u32;
    if let Some(index)=keys.iter().position(|k|k==key) {ids[index]=id;}else{ids.push(id);keys.push(key.into());}
    Session::from_bytes(session.path.clone(),s.rebuild(&BTreeMap::from([(root,format::map_value(&ids,&keys))]),&values)?)
}
fn main()->Result<(),String> {
    let original=Session::open(PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?))?;
    let bytes=original.save.bytes.clone();let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let observed:Snapshot=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let binding=planning_preparation::bind(&original,&observed)?;
    let context=MatchContext{competition:Competition::Amateur,..Default::default()};let mut cases=0;
    for seed in [0,77,32082,u32::MAX] {
        for offset in [0,623] {
            let mut campaign=Generator::from_native_seed(77);
            // Use the public sequence operation to advance the source stream.
            campaign.random_sequence(&vec![0u8;offset],&mut vec![]);
            for human_home in [true,false] {
                let streams=save::InitializedKickoff::from_action_seed(seed,campaign.clone(),human_home)?;
                let state=save::prepare_observed_initialized_match(&binding.session,binding.teams,&streams,&context)?;
                assert_eq!(state.contact_context.campaign_generator,campaign);
                assert_eq!(state.draw_snapshot.generator.index,1);
                assert_eq!(state.draw_snapshot.history,vec![-1;20]);
                assert_eq!(state.draw_snapshot.human,if human_home {[true,false]}else{[false,true]});
                let ai=state.native_ai_snapshot.as_ref().unwrap();assert_eq!(ai.generator.index,0);
                assert_eq!(ai.teams[0].automatic,!human_home);assert_eq!(ai.teams[1].automatic,human_home);
                assert!(!state.draw_snapshot.warnings.iter().any(|s|s.contains("virtual") || s.contains("Explicit seeded")));
                cases+=1;
            }
        }
    }
    let streams=save::InitializedKickoff::from_action_seed(32082,Generator::from_native_seed(1),false)?;
    let mut actual=save::prepare_observed_initialized_match(&binding.session,binding.teams,&streams,&context)?;
    let mut legacy=save::prepare_observed_oriented_seeded_match(&binding.session,binding.teams,
        save::OpponentPreparationSeeds{action_seed:32082,global_seed:1,tour:0},&context,false,false)?;
    // These factories have different input provenance. Compare their ordinary
    // field mechanics without altering either production warning generator.
    actual.draw_snapshot.warnings.clear();legacy.draw_snapshot.warnings.clear();
    assert_eq!(serde_json::to_value(actual).unwrap(),serde_json::to_value(legacy).unwrap());cases+=1;
    let mut invalid=Generator::from_native_seed(1);invalid.words.pop();
    assert!(save::InitializedKickoff::from_action_seed(1,invalid,true).is_err());cases+=1;
    let mut league=context.clone();league.league=Some(LeagueFixture::SeasonStart);
    assert!(save::prepare_observed_initialized_match(&binding.session,binding.teams,&streams,&league).is_err());cases+=1;
    let config=*binding.session.save.roots.get("config").ok_or("Missing config")?;
    let hotseat=append_field(&binding.session,config,"hotseat",vec![format::number_value(1.)])?;
    assert!(save::prepare_observed_initialized_match(&hotseat,binding.teams,&streams,&context).is_err());cases+=1;
    let base=binding.session.save.records.len() as u32;
    let talk=append_field(&binding.session,binding.teams[0],"motivation",vec![format::bytes_value(2,b"yell"),format::number_value(0.),
        format::map_value(&[base,base+1],&["id".into(),"level".into()])])?;
    assert!(save::prepare_observed_initialized_match(&talk,binding.teams,&streams,&context).is_err());cases+=1;
    assert_eq!(std::fs::read(&original.path).map_err(|e|e.to_string())?,bytes);
    assert_eq!(original.save.bytes,bytes);
    println!("{}",serde_json::json!({"cases":cases,"source_save_unchanged":true,
        "both_orientations":true,"nonzero_global_offsets_preserved":true,"legacy_field_mechanics_equal":true,
        "unsupported_boundaries_rejected":true,"source_freshness_certified":false}));Ok(())
}
