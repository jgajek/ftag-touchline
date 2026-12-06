//! Research-only selected manager -> initialized field -> native AI opening.
use ftag_editor::{draw_forecast::Generator,editor::Session,planning_capture,planning_preparation,
    simulation_context::{MatchContext,Competition},simulation_save as save};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {planning:planning_capture::Snapshot,action_seed:u32,campaign_generator:Generator,
    manager_selection_generator:Generator}
#[derive(Serialize)]
struct Output {kickoff:ftag_editor::simulation::State,opening:ftag_editor::native_ai_forecast::Forecast,
    selection:save::SelectedKickoffManager,regressions:usize,source_save_unchanged:bool,
    synthetic_halftime_continuation_checked:bool,source_freshness_certified:bool,product_prediction_enabled:bool}
fn main()->Result<(),String> {
    let original=Session::open(PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?))?;
    let bytes=original.save.bytes.clone();let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let fixture=i.planning.fixture.as_ref().ok_or("Missing fixture")?;
    if fixture.raw.competition!="amateur" {return Err("Diagnostic fixture must be amateur".into());}
    let summary=fixture.summary(&i.planning.identities()?)?;
    let binding=planning_preparation::bind(&original,&i.planning)?;
    let context=MatchContext{competition:Competition::Amateur,weather:fixture.weather.ok_or("Missing weather")?,..Default::default()};
    let selection=save::select_observed_kickoff_manager(&binding.session,binding.teams,0,&context,
        summary.human_home,None,&i.manager_selection_generator)?;
    let streams=save::InitializedKickoff::from_action_seed(i.action_seed,i.campaign_generator.clone(),summary.human_home)?;
    let kickoff=save::prepare_observed_managed_initialized_match(&binding.session,binding.teams,&streams,&context,&selection)?;
    let manager=kickoff.manager_motivation.as_ref().ok_or("Missing manager")?;
    manager.validate_checkpoint(1)?;assert!(manager.preparation.as_ref().unwrap().selected_ai.is_some());
    ftag_editor::preparation_advice::validate(&kickoff)?;
    assert_eq!(manager.boundaries.len(),1);assert_eq!(manager.account.processed,[true,false]);
    let mut regressions=0;
    let strategy=ftag_editor::simulation_adversarial::Strategy{label:"Equivalent source lineup".into(),
        policy:Default::default(),objectives:Default::default(),management:Default::default(),talks:None,
        lineup:Some(ftag_editor::simulation_search::current_lineup(&kickoff)?),edits:vec![]};
    let equivalent=ftag_editor::simulation_search::deploy(&kickoff,&strategy)?;
    if ftag_editor::match_checkpoint::state_digest(&equivalent)?!=ftag_editor::match_checkpoint::state_digest(&kickoff)? {
        let directory=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("test-output");
        for (name,state) in [("before",&kickoff),("after",&equivalent)] {
            let path=directory.join(format!("initialized-template-real-v1-{name}.json"));
            if !path.exists() {
                let packet=ftag_editor::match_execution::Snapshot::capture(&state.contact_context)?;
                std::fs::write(path,serde_json::to_vec(&(state,packet)).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            }
        }
    }
    assert_eq!(ftag_editor::match_checkpoint::state_digest(&equivalent)?,ftag_editor::match_checkpoint::state_digest(&kickoff)?);
    regressions+=1;
    let mut defensive=strategy.clone();
    let lineup=defensive.lineup.as_mut().unwrap();
    let midfield=lineup.iter().position(|p|(4. ..=7.).contains(&p.placement[1])).ok_or("No midfield formation test participant")?;
    let target=[lineup[midfield].placement[0],3.];
    assert!(!lineup.iter().any(|p|p.placement==target));
    let defenders=|items:&[ftag_editor::simulation_adversarial::SetupPlayer]|items.iter().filter(|p|
        ftag_editor::formation_placement::position(p.placement,0.).is_ok_and(|p|p.role==1)).count();
    let count=defenders(lineup);lineup[midfield].placement=target;
    // This retained fixture's depth-three candidate overlaps an opposing
    // forward. Keep that supported-model rejection; use a free own-goal-side
    // defensive square to test the actual D/M/F shape change.
    assert!(ftag_editor::simulation_search::deploy(&kickoff,&defensive).is_err());regressions+=1;
    let target=[0.,1.];
    assert!(!defensive.lineup.as_ref().unwrap().iter().any(|p|p.placement==target));
    defensive.lineup.as_mut().unwrap()[midfield].placement=target;
    let changed=ftag_editor::simulation_search::deploy(&kickoff,&defensive)?;
    assert_eq!(defenders(&ftag_editor::simulation_search::current_lineup(&changed)?),count+1);
    assert_eq!(changed.draw_snapshot.generator,kickoff.draw_snapshot.generator);
    assert_eq!(changed.contact_context.campaign_generator,kickoff.contact_context.campaign_generator);
    assert!(serde_json::to_value(&changed.native_ai_snapshot).unwrap()==serde_json::to_value(&kickoff.native_ai_snapshot).unwrap());
    let own=ftag_editor::simulation_search::human_side(&kickoff)?;
    assert!(serde_json::to_value(&changed.contact_context.restarts[1-own]).unwrap()==serde_json::to_value(&kickoff.contact_context.restarts[1-own]).unwrap());
    regressions+=1;
    let wrong=save::InitializedKickoff::from_action_seed(i.action_seed.wrapping_add(1),i.campaign_generator.clone(),summary.human_home)?;
    assert!(save::prepare_observed_managed_initialized_match(&binding.session,binding.teams,&wrong,&context,&selection).is_err());regressions+=1;
    let mut altered=i.campaign_generator.clone();altered.words[0]^=1;
    let wrong=save::InitializedKickoff::from_action_seed(i.action_seed,altered,summary.human_home)?;
    assert!(save::prepare_observed_managed_initialized_match(&binding.session,binding.teams,&wrong,&context,&selection).is_err());regressions+=1;
    let wrong=save::InitializedKickoff::from_action_seed(i.action_seed,i.campaign_generator.clone(),!summary.human_home)?;
    assert!(save::prepare_observed_managed_initialized_match(&binding.session,binding.teams,&wrong,&context,&selection).is_err());regressions+=1;
    let mut other=planning_preparation::bind(&original,&i.planning)?.session;other.fingerprint.push(0);
    assert!(save::prepare_observed_managed_initialized_match(&other,binding.teams,&streams,&context,&selection).is_err());regressions+=1;
    let ai=kickoff.native_ai_snapshot.as_ref().ok_or("Missing AI")?;
    let side=ai.teams.iter().position(|t|t.automatic).ok_or("Missing AI controller")? as u8;
    let opening=ftag_editor::native_ai_forecast::forecast(&kickoff.scene,&kickoff.draw_snapshot,&kickoff.contact_context,ai,side)?;
    // Exercise the continuation API at a synthetic completed-half boundary.
    // This is not a claim about a played first half or native halftime parity.
    let mut completed=kickoff.clone();
    completed.contact_context.game.duration=45.;
    completed.contact_context.turn_state.as_mut().ok_or("Missing clock")?.terminated=true;
    let packet=ftag_editor::match_execution::Snapshot::capture(&completed.contact_context)?;
    let (mut completed,packet):(ftag_editor::simulation::State,ftag_editor::match_execution::Snapshot)=serde_json::from_str(
        &serde_json::to_string(&(completed,packet)).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    completed.contact_context=packet.restore(&completed.contact_context)?;
    let before=serde_json::to_value(&completed).map_err(|e|e.to_string())?;
    let second=ftag_editor::simulation::start_second_half(&completed,&Default::default())?;
    let continued=second.manager_motivation.as_ref().ok_or("Lost manager continuation")?;
    continued.validate_checkpoint(2)?;
    assert!(continued.native_field_projection);
    assert!(second.contact_context.restarts.iter().all(|r|r.roster.as_ref().unwrap().team_fields.iter()
        .all(|(k,_)|k!="ai_motivation" && k!="motivation")));
    assert_eq!(continued.account.processed,[true,true]);
    assert_eq!(serde_json::to_value(&continued.boundaries[0]).unwrap(),serde_json::to_value(&manager.boundaries[0]).unwrap());
    assert_eq!(serde_json::to_value(&completed).unwrap(),before);regressions+=1;
    let source_save_unchanged=std::fs::read(&original.path).map_err(|e|e.to_string())?==bytes;
    assert!(source_save_unchanged);
    println!("{}",serde_json::to_string(&Output{kickoff,opening,selection,regressions,source_save_unchanged,
        synthetic_halftime_continuation_checked:true,source_freshness_certified:false,product_prediction_enabled:false}).map_err(|e|e.to_string())?);Ok(())
}
