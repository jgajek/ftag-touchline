//! Native seed/cosmetic primitives at explicit entry generators, not full startup.
use ftag_editor::{startup_rng,draw_forecast::Generator};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
#[serde(tag="stage",rename_all="snake_case")]
enum Request {
    ActionSeed{generator:Generator,broadcast_override:Option<u32>},
    WinterKit{generator:Generator,winter:bool,overrides:Option<[u8;2]>},
    PrivateAi{generator:Generator},
    MatchIntro{generator:Generator},
    DemoTeam{generator:Generator,controlled_clubs:Vec<u32>},
    MatchSelection{generator:Generator,weather:ftag_editor::startup_weather::Input,candidates:[Vec<u32>;2]},
    StadiumBackground{generator:Generator,input:ftag_editor::startup_stadium::Input},
    StadiumAsset{generator:Generator,asset:String,mode:ftag_editor::startup_stadium::Mode,
        stadium_seats:Option<f32>,cup_final:bool,team_colors:usize},
}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Request>(&line.map_err(|e|e.to_string())?).map_err(|e|e.to_string()).and_then(|r| {
            match r {
                Request::ActionSeed{generator,broadcast_override}=>serde_json::to_value(startup_rng::action_seed(&generator,broadcast_override)?).map_err(|e|e.to_string()),
                Request::WinterKit{generator,winter,overrides}=>serde_json::to_value(startup_rng::winter_kit(&generator,winter,overrides)?).map_err(|e|e.to_string()),
                Request::PrivateAi{mut generator}=>{let (private,raw)=ftag_editor::native_ai::setup_generator(&mut generator)?;
                    Ok(serde_json::json!({"primary":generator,"private":private,"raw":raw}))},
                Request::MatchIntro{generator}=>serde_json::to_value(startup_rng::match_intro_random_inputs(&generator)?).map_err(|e|e.to_string()),
                Request::DemoTeam{generator,controlled_clubs}=>serde_json::to_value(startup_rng::demo_team_order(&generator,&controlled_clubs)?).map_err(|e|e.to_string()),
                Request::MatchSelection{generator,weather,candidates}=>serde_json::to_value(startup_rng::match_selection_blocks(&generator,&weather,&candidates)?).map_err(|e|e.to_string()),
                Request::StadiumBackground{generator,input}=>serde_json::to_value(ftag_editor::startup_stadium::replay(&input,&generator)?).map_err(|e|e.to_string()),
                Request::StadiumAsset{generator,asset,mode,stadium_seats,cup_final,team_colors}=>{
                    let input=ftag_editor::startup_stadium::Input::for_asset(mode,stadium_seats,cup_final,team_colors,&asset)?;
                    Ok(serde_json::json!({"group_heads":input.group_heads,"replay":ftag_editor::startup_stadium::replay(&input,&generator)?}))
                },
            }
        });
        writeln!(output,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
