//! Save-backed ownership/freshness checks for captured repair-note counts.
use ftag_editor::{editor::Session,format,planning_capture::Snapshot,planning_advisor::{Registry,Request},
    startup_notes::Captured,draw_forecast::Generator,roster::Value};
use std::{io::{self,Read},path::PathBuf,collections::BTreeMap};
fn main()->Result<(),String> {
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
        let mut with=observed.clone();with.startup_notes=None;with.competition_hint="amateur".into();
        for team in &mut with.teams {
            let Value::Object(fields)=team else{return Err("Invalid observed team".into())};
            let list=fields.iter_mut().find(|(k,_)|k=="list").ok_or("Missing observed players")?;
            let Value::Object(players)=&mut list.1 else{return Err("Invalid observed players".into())};
            for (_,player) in players {
                let Value::Object(fields)=player else{return Err("Invalid observed player".into())};
                fields.retain(|(k,_)|k!="card" && k!="card_backup");
                fields.push(("card".into(),Value::Object(vec![("card1".into(),Value::Vector(vec![2.;4]))])));
            }
        }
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
        if registry.validate_campaign_entry(&session,&with,&base.capture).is_ok() {return Err("Missing note state was accepted".into());}
        let baseline=registry.job(&session,&with,&request(base.capture)?)?.prepare()?;
        let digest=ftag_editor::match_checkpoint::state_digest(&baseline)?;
        for side in 0..2 {
            let roster=baseline.contact_context.restarts[side].roster.as_ref().ok_or("Missing fresh roster")?;
            for player in &roster.players {
                let Value::Object(fields)=player else{return Err("Invalid fresh player".into())};
                let field=|key:&str|fields.iter().find(|(k,_)|k==key).map(|(_,v)|v);
                if field("card_backup")!=field("card") {return Err("Fresh match lacks starting-card baseline".into());}
            }
            if roster.active.iter().any(|p|p.card!=0) {return Err("Historical yellow cards loaded as current-match cards".into());}
        }
        for (trauma,card) in [(0,0),(1,2)] {
            let notes=Captured{is_single:true,pending_trauma:trauma,pending_card:card};
            with.startup_notes=Some(notes.clone());let captured=registry.capture(&session,&with)?;
            registry.validate_campaign_entry(&session,&with,&captured.capture)?;
            let job=registry.job(&session,&with,&request(captured.capture.clone())?)?;
            if job.startup_notes()!=Some(&notes) {return Err("Private note state differs from capture".into());}
            if ftag_editor::match_checkpoint::state_digest(&job.prepare()?)?!=digest {return Err("Repair notes changed virtual kickoff".into());}
            let mut rejected=vec![];
            for change in ["trauma","card","missing","invalid","rng","weather"] {
                let mut fresh=with.clone();
                match change {
                    "trauma"=>fresh.startup_notes.as_mut().unwrap().pending_trauma+=1,
                    "card"=>fresh.startup_notes.as_mut().unwrap().pending_card+=1,
                    "missing"=>fresh.startup_notes=None,
                    "invalid"=>fresh.startup_notes.as_mut().unwrap().pending_card=4097,
                    "rng"=>fresh.global_generator.as_mut().unwrap().index+=1,
                    "weather"=>fresh.startup_weather.as_mut().unwrap().input.team=Value::Object(vec![("weather_preset".into(),Value::Number(1.))]),
                    _=>unreachable!(),
                }
                registry.validate(&session,&fresh,&captured.capture)?;
                if registry.validate_campaign_entry(&session,&fresh,&captured.capture).is_ok() {return Err(format!("Stale {change} accepted"));}
                rejected.push(change);
            }
            if job.startup_notes()!=Some(&notes) {return Err("Fresh input mutated the leased job".into());}
            cases.push(serde_json::json!({"human_home":human_home,"notes":notes,"virtual_digest_exact":true,"rejected":rejected}));
        }
    }
    if session.save.bytes!=original || std::fs::read(&session.path).map_err(|e|e.to_string())?!=disk {return Err("Source save changed".into());}
    println!("{}",serde_json::json!({"cases":cases,"synthetic_date_alignment":align,"source_save_unchanged":true,"native_transition_verified":false}));Ok(())
}
