//! JSON-lines research harness for native manager-decision rules.
use ftag_editor::{manager_motivation as m,draw_forecast::Generator,roster::Value};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
#[serde(tag="op",rename_all="snake_case")]
enum Request {
    Ai {team:Value,facts:m::AiFacts,generator:Generator},
    Human {facts:m::HumanFacts},
    League {tour:f32,capacity:f32,points:[f32;2],lost_first_half:bool},
    Cup {facts:m::CupFacts},
    Effects {state:serde_json::Value,side:usize,motivation:Option<ftag_editor::motivation_effects::Motivation>},
    Save {path:std::path::PathBuf,competition:String,national_team:bool},
    Commit {account:ftag_editor::manager_account::Account,half:u8,kind:Option<m::Kind>},
}
fn main() {
    let mut stdout=io::stdout();
    for line in io::stdin().lock().lines() {
        let result:Result<serde_json::Value,String>=(|| {
            let request:Request=serde_json::from_str(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            match request {
                Request::Ai {team,facts,generator}=>serde_json::to_value(m::select_ai(&team,facts,&generator)?),
                Request::Human {facts}=>serde_json::to_value(m::human_options(&facts)?),
                Request::League {tour,capacity,points,lost_first_half}=>serde_json::to_value(m::league_chances(tour,capacity,points,lost_first_half)?),
                Request::Cup {facts}=>serde_json::to_value(m::cup_chances(&facts)?),
                Request::Effects {state,side,motivation}=>{
                    let mut state:ftag_editor::simulation::State=serde_json::from_value(state).map_err(|e|e.to_string())?;
                    let audit=ftag_editor::motivation_effects::apply(&mut state.scene,&mut state.contact_context,side,motivation)?;
                    serde_json::to_value(serde_json::json!({"state":state,"audit":audit}))
                },
                Request::Save {path,competition,national_team}=>{
                    let session=ftag_editor::editor::Session::open(path)?;
                    serde_json::to_value(ftag_editor::manager_account::from_save(&session,&competition,national_team)?)
                },
                Request::Commit {account,half,kind}=>{
                    let (account,payment)=account.commit(half,kind)?;
                    serde_json::to_value(serde_json::json!({"account":account,"payment":payment}))
                },
            }.map_err(|e|e.to_string())
        })();
        writeln!(stdout,"{}",serde_json::to_string(&result).unwrap()).unwrap();stdout.flush().unwrap();
    }
}
