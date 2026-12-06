//! Save-backed ownership/freshness checks for the native inactive peer branch.
use ftag_editor::{editor::Session,format,planning_capture::Snapshot,planning_advisor::{Registry,Request},
    startup_network::Captured,draw_forecast::Generator,roster::Value};
use std::{io::{self,Read},path::PathBuf,collections::BTreeMap};
fn main()->Result<(),String> {
    if std::env::args().any(|a|a=="--classify") {
        let mut text=String::new();io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
        let captured:Captured=serde_json::from_str(&text).map_err(|e|e.to_string())?;
        println!("{}",serde_json::json!({"registration_allowed":captured.registration_without_teardown()?}));return Ok(());
    }
    let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);
    let mut session=Session::open(path)?;let disk=session.save.bytes.clone();
    let mut text=String::new();io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
    let observed:Snapshot=serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let align=std::env::args().any(|a|a=="--align-date-for-test");
    if align {
        let save=&session.save;let campaign=*save.roots.get("campaign").ok_or("Missing campaign")?;
        let day=save.field(save.field(campaign,"calendar")?,"world")?;let mut changes=BTreeMap::new();
        for (key,n) in [("year",observed.date.year),("month",observed.date.month as i32),("day",observed.date.day as i32)] {
            changes.insert(save.follow(save.field(day,key)?)?,format::number_value(n as f32));
        }
        session=Session::from_bytes(session.path.clone(),save.rebuild(&changes,&[])?)?;
    }
    let original=session.save.bytes.clone();let mut cases=vec![];
    for human_home in [true,false] {
        let mut with=observed.clone();with.startup_network=None;with.startup_notes=Some(ftag_editor::startup_notes::Captured{is_single:true,pending_trauma:0,pending_card:0});with.competition_hint="amateur".into();
        let participants=with.identities()?;let mut setup=participants.clone();if !human_home {setup.swap(0,1);}
        with.fixture=Some(ftag_editor::planning_fixture::Facts::capture(ftag_editor::live_fixture::Raw {
            competition:"amateur".into(),match_tour:Value::Number(0.),date:with.date,setup:setup.clone(),cup:None,
        },Some(&Value::Text("snow".into())),&participants)?);
        with.global_generator=Some(Generator::from_native_seed(2));
        with.startup_weather=Some(ftag_editor::startup_weather::Captured{competition:"amateur".into(),date:with.date,
            home:setup[0].clone(),stored_weather:Some("snow".into()),input:ftag_editor::startup_weather::Input {
                country:setup[0].country.clone(),month:with.date.month,team:Value::Object(vec![]),
                modification:None,finals_override:false,default_only:false,
            }});
        let mut registry=Registry::default();let base=registry.capture(&session,&with)?;
        let request=|token:String|->Result<Request,String>{serde_json::from_value(serde_json::json!({
            "capture":token,"seeds":{"action_seed":11475,"global_seed":771,"tour":0},
            "manager_decisions":false,"use_observed_fixture":true,
        })).map_err(|e|e.to_string())};
        if registry.validate_tactical_entry(&session,&with,&base.capture).is_ok() {return Err("Missing note state was accepted".into());}
        let baseline=registry.job(&session,&with,&request(base.capture)?)?.prepare()?;
        let digest=ftag_editor::match_checkpoint::state_digest(&baseline)?;
        for refs in [None,Some(1),Some(2)] {
            let notes=Captured{direct_mode_vtable:true,peers_present:[true,false],old_handler_references:refs,peers:[Some(ftag_editor::startup_network::Peer{flags:0,task_count:0,entry_count:0,lobby_present:false,script_handles:[false,false]}),None]};
            with.startup_network=Some(notes.clone());let captured=registry.capture(&session,&with)?;
            registry.validate_tactical_entry(&session,&with,&captured.capture)?;
            let job=registry.job(&session,&with,&request(captured.capture.clone())?)?;
            if job.startup_network()!=Some(&notes) {return Err("Private peer state differs from capture".into());}
            if job.startup_network().unwrap().registration_without_teardown()?!=refs.is_none_or(|n|n>1) {return Err("Peer branch guard disagrees".into());}
            if ftag_editor::match_checkpoint::state_digest(&job.prepare()?)?!=digest {return Err("Repair notes changed virtual kickoff".into());}
            let mut rejected=vec![];
            for change in ["vtable","peer0","peer1","refs","missing","invalid","rng","weather","notes","flags","tasks","entries","lobby","script0","script1"] {
                let mut fresh=with.clone();
                match change {
                    "vtable"=>fresh.startup_network.as_mut().unwrap().direct_mode_vtable=false,
                    "peer0"=>fresh.startup_network.as_mut().unwrap().peers[0]=None,
                    "flags"=>fresh.startup_network.as_mut().unwrap().peers[0].as_mut().unwrap().flags=1,
                    "tasks"=>fresh.startup_network.as_mut().unwrap().peers[0].as_mut().unwrap().task_count=1,
                    "entries"=>fresh.startup_network.as_mut().unwrap().peers[0].as_mut().unwrap().entry_count=1,
                    "lobby"=>fresh.startup_network.as_mut().unwrap().peers[0].as_mut().unwrap().lobby_present=true,
                    "script0"=>fresh.startup_network.as_mut().unwrap().peers[0].as_mut().unwrap().script_handles[0]=true,
                    "script1"=>fresh.startup_network.as_mut().unwrap().peers[0].as_mut().unwrap().script_handles[1]=true,
                    "peer1"=>fresh.startup_network.as_mut().unwrap().peers_present[1]=true,
                    "refs"=>fresh.startup_network.as_mut().unwrap().old_handler_references=Some(3),
                    "notes"=>fresh.startup_notes.as_mut().unwrap().pending_card=1,
                    "missing"=>fresh.startup_network=None,
                    "invalid"=>fresh.startup_network.as_mut().unwrap().old_handler_references=Some(0),
                    "rng"=>fresh.global_generator.as_mut().unwrap().index+=1,
                    "weather"=>fresh.startup_weather.as_mut().unwrap().input.team=Value::Object(vec![("weather_preset".into(),Value::Number(1.))]),
                    _=>unreachable!(),
                }
                registry.validate(&session,&fresh,&captured.capture)?;
                if registry.validate_tactical_entry(&session,&fresh,&captured.capture).is_ok() {return Err(format!("Stale {change} accepted"));}
                rejected.push(change);
            }
            if job.startup_network()!=Some(&notes) {return Err("Fresh input mutated the leased job".into());}
            cases.push(serde_json::json!({"human_home":human_home,"notes":notes,"virtual_digest_exact":true,"rejected":rejected}));
        }
    }
    if session.save.bytes!=original || std::fs::read(&session.path).map_err(|e|e.to_string())?!=disk {return Err("Source save changed".into());}
    println!("{}",serde_json::json!({"cases":cases,"synthetic_date_alignment":align,"source_save_unchanged":true,"native_transition_verified":false}));Ok(())
}
