//! Explicit random inputs for ui/tactic/tactic.reset_bg_image.
//! Asset descriptors and native rendering callbacks must be supplied separately.
use crate::{draw_forecast::Generator,format::Result};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,sync::OnceLock};

#[derive(Deserialize)]
struct Assets {backgrounds:BTreeMap<String,Vec<usize>>}
fn assets()->&'static Assets {
    static DATA:OnceLock<Assets>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/startup_stadium_assets.json")).unwrap())
}
/// Verified stock composite descriptors. Callers must separately bind installed
/// asset hashes/modification state before treating these as native entry facts.
pub fn asset_group_heads(id:&str)->Result<&'static [usize]> {
    assets().backgrounds.get(id).map(Vec::as_slice)
        .ok_or_else(||"Unknown native spectator background asset".into())
}

#[derive(Clone,Copy,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Mode {Campaign,Hotseat,Hotseat2}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub mode:Mode,pub stadium_seats:Option<f32>,pub cup_final:bool,
    pub team_colors:usize,
    /// Ordered fan groups and the number of `c` head sprites in each descriptor.
    /// Other sprite types consume no skin-selection word.
    pub group_heads:Vec<usize>,
}
impl Input {
    pub fn for_asset(mode:Mode,stadium_seats:Option<f32>,cup_final:bool,team_colors:usize,id:&str)->Result<Self> {
        Ok(Self{mode,stadium_seats,cup_final,team_colors,group_heads:asset_group_heads(id)?.to_vec()})
    }
}
#[derive(Serialize)]
pub struct Group {pub home_color:bool,pub skin_rolls:Vec<f32>}
#[derive(Serialize)]
pub struct Replay {
    pub global:Generator,pub raw:Vec<u32>,pub initial_density:f32,pub density:f32,
    pub cup_color_samples:Vec<f32>,pub groups:Vec<Group>,pub visibility_keys:Vec<f32>,
    pub visible_count:usize,
}
/// Source order: density, optional cup-final colors, each group's color then its
/// head skin rolls, and finally one visibility key per head. The initial density
/// roll occurs even when stadiumSeats or cup_final subsequently replaces it.
/// This returns random inputs; it does not apply textures or native sort().
pub fn replay(input:&Input,entry:&Generator)->Result<Replay> {
    entry.validate()?;
    let total=input.group_heads.iter().try_fold(0usize,|s,&n|s.checked_add(n))
        .ok_or("Spectator descriptor size overflow")?;
    if input.group_heads.len()>256 || total>4096 || input.team_colors==0 || input.team_colors>128
        || input.stadium_seats.is_some_and(|n|!n.is_finite() || !(0. ..=1.).contains(&n)) {
        return Err("Spectator random block exceeds ordinary descriptor/density bounds".into());
    }
    let mut global=entry.clone();let mut raw=vec![];
    let initial_density=global.float(1.,&mut raw);
    let mut density=input.stadium_seats.unwrap_or(initial_density);
    let mut cup_color_samples=vec![];
    if input.cup_final {
        for _ in 0..2 {cup_color_samples.push(global.float(input.team_colors as f32,&mut raw));}
        density=1.;
    }
    let color_rate=if matches!(input.mode,Mode::Hotseat2) {0.5}else{1.};
    let mut groups=vec![];
    for &heads in &input.group_heads {
        let home_color=global.float(1.,&mut raw)<color_rate;
        let skin_rolls=(0..heads).map(|_|global.float(1.,&mut raw)).collect();
        groups.push(Group{home_color,skin_rolls});
    }
    let n=density*total as f32;
    let requested=if density>0. && n<3. && total>=3 {3.}else{n};
    let visible_count=(requested.floor() as usize).min(total);
    let visibility_keys=(0..total).map(|_|global.float(1.,&mut raw)).collect();
    Ok(Replay{global,raw,initial_density,density,cup_color_samples,groups,visibility_keys,visible_count})
}
