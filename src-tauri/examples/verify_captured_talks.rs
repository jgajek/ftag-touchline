//! Observed-planning API regression with explicitly synthetic paid-talk inputs.
use ftag_editor::{editor::Session,planning_capture::Snapshot,planning_preparation::bind,
    roster::Value,simulation_save as save,simulation_context::{MatchContext,Competition},
    simulation_adversarial::{Strategy,Talks},simulation_search,manager_motivation::Kind};
use std::{io::{self,Read},path::PathBuf};
fn put(v:&mut Value,key:&str,value:Value) {
    let entries=match v {Value::Object(v)|Value::Table(v)=>v,_=>panic!("Expected collection")};
    if let Some((_,v))=entries.iter_mut().find(|(k,_)|k==key) {*v=value;}else{entries.push((key.into(),value));}
}
fn main()->Result<(),String> {
    let source=Session::open(PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?))?;
    let bytes=source.save.bytes.clone();let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let original:Snapshot=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let context=MatchContext{competition:Competition::Amateur,..Default::default()};
    let mut cases=vec![];
    for human_home in [true,false] {for (name,kind) in [("yell",Kind::Yell),("inspire",Kind::Inspire),("relax",Kind::Relax),("important",Kind::Important)] {
        let mut p=original.clone();p.decision_inputs_version=1;
        let manager=p.manager.as_mut().ok_or("Missing manager")?;
        put(manager,"ability",Value::Object(["yell","inspire","relax","important"].into_iter().map(|k|(k.into(),Value::Number(2.))).collect()));
        put(manager,"motivating",Value::Object(vec![("important".into(),Value::Number(1.))]));
        put(manager,"reputation",Value::Vector(vec![0.]));
        put(&mut p.teams[0],"motivation",Value::Object(vec![("id".into(),Value::Text(name.into())),("level".into(),Value::Number(1.))]));
        let binding=bind(&source,&p)?;
        let state=save::prepare_observed_oriented_seeded_match(&binding.session,binding.teams,
            save::OpponentPreparationSeeds{action_seed:55265,global_seed:77,tour:0},&context,true,human_home)?;
        let m=state.manager_motivation.as_ref().ok_or("Missing manager")?;m.validate_checkpoint(1)?;
        assert!(m.boundaries[0].payment.already_paid);assert_eq!(m.boundaries[0].payment.cost,0.);
        assert_eq!(m.account.fame,vec![0]);assert_eq!(m.account.important_used,[1.,0.]);
        assert_eq!(m.account.selected[0].unwrap().id,kind);
        let mut strategy=Strategy{label:"Preserve captured paid talk".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),lineup:Some(simulation_search::current_lineup(&state)?),edits:vec![],talks:None};
        let rebuilt=simulation_search::deploy(&state,&strategy)?;
        assert_eq!(ftag_editor::match_checkpoint::state_digest(&state)?,ftag_editor::match_checkpoint::state_digest(&rebuilt)?);
        let mut defensive=strategy.clone();let lineup=defensive.lineup.as_mut().unwrap();
        let midfield=lineup.iter().position(|p|(4. ..=7.).contains(&p.placement[1])).ok_or("Missing midfield test participant")?;
        assert!(!lineup.iter().any(|p|p.placement==[0.,1.]));
        let defenders=|items:&[ftag_editor::simulation_adversarial::SetupPlayer]|items.iter().filter(|p|
            ftag_editor::formation_placement::position(p.placement,0.).is_ok_and(|p|p.role==1)).count();
        let before=defenders(lineup);lineup[midfield].placement=[0.,1.];assert_eq!(defenders(lineup),before+1);
        let changed=simulation_search::deploy(&state,&defensive)?;
        let changed_manager=changed.manager_motivation.as_ref().unwrap();
        assert!(changed_manager.boundaries[0].payment.already_paid);assert_eq!(changed_manager.account.fame,vec![0]);
        assert_eq!(changed_manager.account.selected[0].unwrap().id,kind);
        assert_eq!(serde_json::to_vec(&changed.draw_snapshot).unwrap(),serde_json::to_vec(&state.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_vec(&changed.native_ai_snapshot).unwrap(),serde_json::to_vec(&state.native_ai_snapshot).unwrap());
        assert_eq!(serde_json::to_vec(&changed.contact_context.campaign_generator).unwrap(),serde_json::to_vec(&state.contact_context.campaign_generator).unwrap());
        strategy.talks=Some(Talks{kickoff:None,halftime:None});assert!(simulation_search::deploy(&state,&strategy).is_err());
        let mut completed=state.clone();completed.contact_context.game.duration=45.;
        completed.contact_context.turn_state.as_mut().unwrap().terminated=true;
        let second=ftag_editor::simulation::start_second_half(&completed,&Default::default())?;
        let m=second.manager_motivation.as_ref().unwrap();m.validate_checkpoint(2)?;
        assert_eq!(m.account.fame,vec![0]);assert_eq!(m.account.important_used,[1.,0.]);
        assert_eq!(m.account.selected[1].is_some(),kind==Kind::Important);
        cases.push(serde_json::json!({"kind":name,"human_home":human_home,"fixed_talk_retained":true,
            "identical_lineup_full_digest":true,"midfielder_to_defender_preserves_paid_talk_and_rng":true,
            "synthetic_halftime_no_second_payment":true}));
    }}
    assert_eq!(source.save.bytes,bytes);
    println!("{}",serde_json::json!({"cases":cases,"source_save_unchanged":true,"synthetic_paid_inputs":true,
        "native_paid_talk_parity_claimed":false,"native_halftime_parity_claimed":false}));Ok(())
}
