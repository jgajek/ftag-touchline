//! Research-only composition at the exact post-action-seed global boundary.
//! Callers own route, asset/modification and scheduler guards. This is not a
//! reconstructed tactical State and does not enable scheduled-match advice.
use ftag_editor::{draw_forecast::Generator,startup_banners,startup_referee,
    startup_rng,startup_stadium,startup_weather};
use serde::Deserialize;
use std::io::{self,BufRead,Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    generator:Generator,winter:bool,kit_overrides:Option<[u8;2]>,
    banners:startup_banners::Input,referee:startup_referee::Input,
    asset:String,mode:startup_stadium::Mode,stadium_seats:Option<f32>,
    cup_final:bool,team_colors:usize,later_fixture_weather:startup_weather::Input,
}
fn run(i:Input)->Result<serde_json::Value,String> {
    let stadium=startup_stadium::Input::for_asset(i.mode,i.stadium_seats,i.cup_final,i.team_colors,&i.asset)?;
    let kit=startup_rng::winter_kit(&i.generator,i.winter,i.kit_overrides)?;
    let banners=startup_banners::replay(&i.banners,&kit.global)?;
    let referee=startup_referee::replay(&i.referee,&banners.global)?;
    let background=startup_stadium::replay(&stadium,&referee.global)?;
    let weather=startup_weather::replay(&i.later_fixture_weather,&background.global)?;
    let mut raw=Vec::new();let mut stages=Vec::new();
    let mut before=i.generator.index;
    for (name,after,words) in [
        ("setup_suit",kit.global.index,&kit.raw),
        ("banner.prepare_stadium",banners.global.index,&banners.raw),
        ("field_action.setup_begin.referee",referee.global.index,&referee.raw),
        ("tactic.reset_bg_image",background.global.index,&background.raw),
        ("single.do_play.later_fixture_weather",weather.generator.index,&weather.raw),
    ] {
        stages.push(serde_json::json!({"name":name,"before":before,"after":after,"raw":words}));
        raw.extend_from_slice(words);before=after;
    }
    Ok(serde_json::json!({"global":weather.generator,"raw":raw,"stages":stages,
        "kit":kit,"banners":banners,"referee":referee,"background":background,"weather":weather,
        "group_heads":stadium.group_heads,"native_callbacks_certified":false,
        "complete_kickoff_reconstruction":false,"product_prediction_enabled":false}))
}
fn main()->Result<(),String> {
    let mut out=io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let result=serde_json::from_str::<Input>(&line.map_err(|e|e.to_string())?)
            .map_err(|e|e.to_string()).and_then(run);
        writeln!(out,"{}",serde_json::to_string(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        out.flush().map_err(|e|e.to_string())?;
    }
    Ok(())
}
