//! Isolated native tactical-startup RNG steps. Each function accepts its exact
//! entry generator; no intervening UI, repair or referee draws are invented.
use crate::{draw_forecast::Generator,format::Result};
use serde::{Deserialize,Serialize};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicEntry {pub group:String,pub id:String}
#[derive(Serialize)]
pub struct MusicChoice {
    pub global:Generator,pub raw:Vec<u32>,pub selected:Option<MusicEntry>,pub history:Vec<MusicEntry>,
}
/// Conditional ui/music.change selection: empty explicit id, repeat_mode=false,
/// and ordinary history of at most ten entries. This does not decide whether a
/// music timer fires, invoke audio, or predict other startup/scheduler work.
/// None means only the bounded draw prefix was replayed; native would continue.
pub fn automatic_music_choice(global:&Generator,history:&[MusicEntry],draw_budget:usize)->Result<MusicChoice> {
    global.validate()?;
    if history.len()>10 || draw_budget>4096 {return Err("Music replay exceeds ordinary history/draw bounds".into());}
    let last=history.iter().rev().find(|e|e.group=="a" || e.group=="b").map(|e|e.group.as_str()).unwrap_or("b");
    let group=if last=="b" {"a"} else {"b"};
    let mut global=global.clone();let mut raw=vec![];
    let mut next_history=history.to_vec();let mut selected=None;
    for _ in 0..draw_budget {
        // Native IntRnd/intrnd excludes the bound; RoundRnd is inclusive.
        let number=global.integer(22,&mut raw);
        let id=format!("music{group}_{number:02}");
        if history.iter().any(|e|e.id==id) {continue;}
        let entry=MusicEntry{group:group.into(),id};next_history.push(entry.clone());
        if next_history.len()>10 {next_history.remove(0);}
        selected=Some(entry);break;
    }
    Ok(MusicChoice{global,raw,selected,history:next_history})
}

#[derive(Serialize)]
pub struct MatchIntroRandomInputs {
    pub global:Generator,pub raw:Vec<u32>,pub pose_order:Vec<u8>,
    pub greeting_fraction:f32,pub movement_order:Vec<u8>,
}
/// match_select.get_rand_anim's unconditional random inputs, in source order.
/// Excluding the other portrait's pose/movement and formatting the animation
/// string happen afterward without further draws. Portrait selection, texture
/// loading, UI events and refresh work are outside this isolated stage.
pub fn match_intro_random_inputs(global:&Generator)->Result<MatchIntroRandomInputs> {
    global.validate()?;let mut global=global.clone();let mut raw=vec![];
    let pose_order=global.random_sequence(&[0u8,1,2],&mut raw);
    let greeting_fraction=global.float(0.5,&mut raw)+0.5;
    let movement_order=global.random_sequence(&[0u8,1,2,3],&mut raw);
    Ok(MatchIntroRandomInputs{global,raw,pose_order,greeting_fraction,movement_order})
}

#[derive(Serialize)]
pub struct DemoTeamOrder {
    pub global:Generator,pub raw:Vec<u32>,pub order:Vec<u32>,pub selected:u32,
}
/// def/region/demo_team.extract begins by randomizing campaign.play_team.
/// Its first club supplies the saved preview, including in a one-club campaign.
/// This models only that explicit random block, not the other save callbacks.
pub fn demo_team_order(global:&Generator,controlled_clubs:&[u32])->Result<DemoTeamOrder> {
    global.validate()?;
    if controlled_clubs.is_empty() || controlled_clubs.len()>128 {
        return Err("Demo-team selection requires 1–128 controlled clubs".into());
    }
    let mut global=global.clone();let mut raw=vec![];
    let order=global.random_sequence(controlled_clubs,&mut raw);
    let selected=order[0];
    Ok(DemoTeamOrder{global,raw,order,selected})
}

#[derive(Serialize)]
pub struct PortraitRandomBlock {
    pub selected_player:u32,pub selection_raw:Vec<u32>,pub animation:MatchIntroRandomInputs,
}
#[derive(Serialize)]
pub struct MatchSelectionBlocks {
    pub global:Generator,pub raw:Vec<u32>,pub weather:[crate::startup_weather::Replay;2],
    pub portraits:[PortraitRandomBlock;2],
}
/// Explicit random blocks on the ordinary preparation -> match-selection route:
/// match_preparing checks the fixture, show_campaign checks it again, then show
/// selects each portrait and its animation. Candidates must already be filtered
/// in native roster order (on-field, non-goalkeeper). Both weather calls require
/// the same supplied inputs. This is not a renderer/scheduler replay: intervening
/// native callbacks or refresh events must be accounted for separately.
pub fn match_selection_blocks(global:&Generator,weather:&crate::startup_weather::Input,
    candidates:&[Vec<u32>;2])->Result<MatchSelectionBlocks> {
    global.validate()?;
    if candidates.iter().any(|v|v.is_empty() || v.len()>128) {
        return Err("Match portraits require 1–128 eligible players per team".into());
    }
    let a=crate::startup_weather::replay(weather,global)?;
    let b=crate::startup_weather::replay(weather,&a.generator)?;
    let mut global=b.generator.clone();let mut raw=a.raw.clone();raw.extend_from_slice(&b.raw);
    let mut portrait=|players:&[u32]|->Result<PortraitRandomBlock> {
        let mut selection_raw=vec![];
        let selected_player=players[global.integer(players.len() as u32,&mut selection_raw) as usize];
        raw.extend_from_slice(&selection_raw);
        let animation=match_intro_random_inputs(&global)?;
        raw.extend_from_slice(&animation.raw);global=animation.global.clone();
        Ok(PortraitRandomBlock{selected_player,selection_raw,animation})
    };
    let portraits=[portrait(&candidates[0])?,portrait(&candidates[1])?];
    Ok(MatchSelectionBlocks{global,raw,weather:[a,b],portraits})
}

#[derive(Serialize)]
pub struct ActionSeed {
    pub global:Generator,pub primary:Generator,pub raw:Vec<u32>,
    pub sampled_seed:u32,pub selected_seed:u32,
}
/// tactic_setup.setup_rgen always consumes intRnd(65536) from the GLOBAL
/// stream, even if a broadcast then replaces the sampled action seed.
pub fn action_seed(global:&Generator,broadcast_override:Option<u32>)->Result<ActionSeed> {
    global.validate()?;let mut global=global.clone();let mut raw=vec![];
    let sampled_seed=global.integer(65536,&mut raw);
    let selected_seed=broadcast_override.unwrap_or(sampled_seed);
    Ok(ActionSeed{global,primary:Generator::from_native_seed(selected_seed),raw,sampled_seed,selected_seed})
}
#[derive(Serialize)]
pub struct WinterKit {
    pub global:Generator,pub raw:Vec<u32>,pub randomized:[u8;2],pub applied:[u8;2],
}
/// tactic_setup.setup_suit consumes a global FloatRnd before checking the
/// season, then applies explicit kit options last. Team suit-color decoding
/// and any intervening startup calls are outside this isolated step.
pub fn winter_kit(global:&Generator,winter:bool,overrides:Option<[u8;2]>)->Result<WinterKit> {
    global.validate()?;
    if overrides.is_some_and(|v|v.iter().any(|n|*n>3)) {return Err("Invalid native winter-kit override".into());}
    let mut global=global.clone();let mut raw=vec![];
    let randomized=if global.float(1.,&mut raw)>0.5 {[1,3]}else{[3,1]};
    let applied=overrides.unwrap_or(if winter {randomized}else{[0,0]});
    Ok(WinterKit{global,raw,randomized,applied})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn broadcast_override_keeps_the_unconditional_global_draw() {
        let g=Generator::from_native_seed(2);let a=action_seed(&g,None).unwrap();let b=action_seed(&g,Some(77)).unwrap();
        assert_eq!(a.global,b.global);assert_eq!(a.raw,b.raw);assert_eq!(a.sampled_seed,b.sampled_seed);
        assert_eq!(b.selected_seed,77);assert_eq!(b.primary,Generator::from_native_seed(77));assert_eq!(g.index,0);
    }
    #[test]
    fn summer_and_explicit_options_keep_the_winter_draw() {
        let g=Generator::from_native_seed(2);let winter=winter_kit(&g,true,None).unwrap();
        let summer=winter_kit(&g,false,None).unwrap();let explicit=winter_kit(&g,false,Some([3,1])).unwrap();
        assert_eq!(summer.applied,[0,0]);assert_eq!(explicit.applied,[3,1]);
        assert_eq!(winter.global,summer.global);assert_eq!(summer.global,explicit.global);assert_eq!(winter.raw,explicit.raw);
    }
    #[test]
    fn global_cosmetics_do_not_advance_the_primary_or_private_ai() {
        let mut seed=action_seed(&Generator::from_native_seed(2),None).unwrap();let original=seed.primary.clone();
        let _kit=winter_kit(&seed.global,true,None).unwrap();assert_eq!(seed.primary,original);
        let (private,raw)=crate::native_ai::setup_generator(&mut seed.primary).unwrap();
        assert_eq!(seed.primary.index,1);assert_eq!(private.index,0);assert_eq!(raw.len(),1);
    }
    #[test]
    fn zero_seed_draw_retains_raw_zero_but_uses_native_zero_normalization() {
        let g=Generator{seed:1,index:0,cursor:0,words:vec![0;624]};let a=action_seed(&g,None).unwrap();
        assert_eq!(a.sampled_seed,0);assert_eq!(a.selected_seed,0);assert_eq!(a.raw,[0]);assert_eq!(a.primary.seed,1);
        assert!(winter_kit(&g,true,Some([4,0])).is_err());assert_eq!(g.index,0);
    }
}
