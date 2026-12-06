//! Research composition of explicit RNG blocks on a declared ordinary UI route.
//! Not a native callback/scheduler replay and never enables product prediction.
use ftag_editor::{draw_forecast::Generator,manager_motivation::{self,AiFacts},
    roster::Value,startup_rng,startup_weather};
use serde::Deserialize;
use std::io::{self,BufRead,Write};
#[derive(Deserialize)]
struct Input {
    generator:Generator,weather:startup_weather::Input,candidates:[Vec<u32>;2],
    controlled_clubs:Vec<u32>,ai_team:Value,ai_facts:AiFacts,
}
fn run(i:Input)->Result<serde_json::Value,String> {
    if i.ai_facts.half!=1 || i.ai_facts.debug_mode || !i.ai_facts.eligible {
        return Err("Declared route requires eligible first-half away-human AI selection".into());
    }
    let mut global=i.generator;let mut stages=vec![];
    let mut weather=|name:&str|->Result<(),String> {
        let before=global.index;let result=startup_weather::replay(&i.weather,&global)?;
        stages.push(serde_json::json!({"name":name,"before":before,"after":result.generator.index,"raw":result.raw}));
        global=result.generator;Ok(())
    };
    // Main campaign screen restored to an ordinary same-day match, with its
    // preparation dialog already visible. Other load2 branches are not modeled.
    weather("mainSingle.screen_show/load_play_mode/load2.fixture")?;
    weather("load_play_mode/match_preparing.show.fixture")?;
    let before=global.index;
    let selection=startup_rng::match_selection_blocks(&global,&i.weather,&i.candidates)?;
    stages.push(serde_json::json!({"name":"match_preparing.on_button_select/show_campaign/show.random_blocks",
        "before":before,"after":selection.global.index,"raw":selection.raw}));
    global=selection.global;
    let before=global.index;let check=startup_weather::replay(&i.weather,&global)?;
    stages.push(serde_json::json!({"name":"on_button_play_campaign.fixture","before":before,
        "after":check.generator.index,"raw":check.raw}));global=check.generator;
    // Declared save guards hold and the controlled-club list is supplied.
    let before=global.index;let demo=startup_rng::demo_team_order(&global,&i.controlled_clubs)?;
    stages.push(serde_json::json!({"name":"saveGame/demo_team.controlled_clubs","before":before,
        "after":demo.global.index,"raw":demo.raw}));global=demo.global;
    let before=global.index;let check=startup_weather::replay(&i.weather,&global)?;
    stages.push(serde_json::json!({"name":"playNextMatch.fixture","before":before,
        "after":check.generator.index,"raw":check.raw}));global=check.generator;
    let before=global.index;let ai=manager_motivation::select_ai(&i.ai_team,i.ai_facts,&global)?;
    stages.push(serde_json::json!({"name":"playNextMatch.home_ai_motivation","before":before,
        "after":ai.generator.index,"raw":ai.raw}));global=ai.generator;
    let before=global.index;let seed=startup_rng::action_seed(&global,None)?;
    stages.push(serde_json::json!({"name":"setup_rgen","before":before,
        "after":seed.global.index,"raw":seed.raw}));
    Ok(serde_json::json!({"global":seed.global,"primary":seed.primary,"action_seed":seed.selected_seed,
        "ai_team":ai.team,"stages":stages,"native_callbacks_certified":false,
        "scheduled_kickoff_prediction_verified":false,"product_prediction_enabled":false}))
}
fn main()->Result<(),String> {
    let mut output=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let r=serde_json::from_str::<Input>(&line.map_err(|e|e.to_string())?)
            .map_err(|e|e.to_string()).and_then(run);
        writeln!(output,"{}",serde_json::to_string(&r).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        output.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
