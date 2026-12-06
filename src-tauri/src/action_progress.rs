//! Installed action.class_exp, score_success and field-team statistic updates.
use crate::{
    discipline::Captured,
    format::Result,
    roster::{Capture, Value},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};
#[derive(Deserialize)]
struct Class {
    short: String,
    base: Option<String>,
    exp: Option<String>,
}
#[derive(Deserialize)]
struct Rules {
    classes: BTreeMap<String, Class>,
    class_order: Vec<String>,
    max_generic: f32,
    max_special: f32,
    compatible_basic: BTreeMap<String, Vec<String>>,
    class_next: BTreeMap<String, Vec<String>>,
    learning_columns: Vec<Vec<Option<String>>>,
    awards: BTreeMap<String, BTreeMap<String, f32>>,
    gk_bonus: f32,
    special_bonus: f32,
    scouting_match_action: f32,
    flank_score: BTreeMap<String, f32>,
    long_pass_score: BTreeMap<String, f32>,
    gk_save_score: f32,
    df_save_score: f32,
    goal_score: f32,
    self_goal_score: f32,
    gk_suffer_score: f32,
    throw_score: BTreeMap<String, f32>,
    cross_score: BTreeMap<String, f32>,
    goal_pass_score: f32,
    goal_throw_score: f32,
    movement_energy: BTreeMap<String, BTreeMap<String, f32>>,
    attribute_energy: BTreeMap<String, f32>,
}
fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES
        .get_or_init(|| serde_json::from_str(include_str!("../data/action-progress.json")).unwrap())
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Grant {
    pub class: String,
    pub display_class: String,
    pub index: usize,
    pub amount: f32,
}
fn number(v: f32) -> Result<Value> {
    if !v.is_finite() {
        return Err("Invalid native action progress total".into());
    }
    Ok(Value::Number(v as f64))
}
fn strings(v: &Value) -> Result<Vec<&str>> {
    match v {
        Value::Null => Ok(vec![]),
        Value::Object(rows) | Value::Table(rows) => rows
            .iter()
            .map(|(_, v)| {
                v.text()
                    .ok_or_else(|| "Invalid native learned class list".into())
            })
            .collect(),
        _ => Err("Invalid native learned class list".into()),
    }
}
fn optional(v: &Value, key: &str) -> Result<f32> {
    match v.member(key) {
        None | Some(Value::Null) => Ok(0.),
        Some(v) => v.number(),
    }
}
/// action.class_exp_default, used by the post-match playing bonus. Unlike an
/// action grant, an incompatible placement falls back to the first learned
/// specialist class. The campaign placement is [row,column] on the home side.
pub(crate) fn default_class_experience_index(man:&Value,placement:[f32;2],mode:f32)->Result<Option<usize>> {
    if mode==0. {return Ok(None);}
    let d=rules();
    let star=man.required("class_star")?.number()?;
    let learned=man.member("class2").map(strings).transpose()?;
    if star>=if learned.is_some() {d.max_special} else {d.max_generic} {return Ok(None);}
    let mut selected=if star>1. && learned.is_none() {
        let basic=["gk","df","mf","fw"][man.basic_class()?];
        let exp=d.classes[basic].exp.as_ref().ok_or("Missing universal experience class")?;
        d.classes.get(exp).ok_or("Unknown universal experience class")?
    } else {
        let [row,column]=placement;
        if [row,column].iter().any(|v|!v.is_finite() || v.fract()!=0.) {
            return Err("Invalid default experience placement".into());
        }
        let x=11-column as i32;
        if !(0..=11).contains(&x) || !(-1. ..=7.).contains(&row) {return Ok(None);}
        let Some(name)=d.learning_columns[x as usize][(row as i32+1) as usize].as_deref() else {return Ok(None);};
        d.classes.get(name).ok_or("Unknown placement experience class")?
    };
    if let Some(learned)=learned {
        if selected.base.is_none() {return Ok(None);}
        let first=learned.first().ok_or("Empty learned specialist class list")?;
        if !learned.contains(&selected.short.as_str())
            && !d.class_next.get(*first).is_some_and(|next|next.contains(&selected.short)) {
            selected=d.classes.get(*first).ok_or("Unknown learned specialist class")?;
        }
        if star-learned.len() as f32>=d.max_special-4.
            && learned.contains(&selected.short.as_str()) {return Ok(None);}
    }
    d.class_order.iter().position(|c|c==&selected.short).map(Some)
        .ok_or_else(||"Native default class is not in the XP vector".into())
}
fn grant(
    roster: &mut Capture,
    field_id: u32,
    mode: f32,
    title: &str,
    success: u8,
    position: Option<[i32; 2]>,
    side: usize,
) -> Result<Option<Grant>> {
    if !mode.is_finite() || success > 2 {
        return Err("Invalid native class experience request".into());
    }
    if mode == 0. || mode == 1. && !roster.profile {
        return Ok(None);
    }
    let slot = roster
        .active
        .iter()
        .position(|m| m.field_id == field_id)
        .ok_or("Missing native experience player")?;
    let identity = &roster.active[slot];
    let mut runtime = identity
        .runtime
        .as_ref()
        .ok_or("Missing native experience runtime")?
        .values
        .clone();
    let class = runtime
        .required("class")?
        .text()
        .ok_or("Invalid native experience class")?;
    let d = rules();
    let current = d
        .classes
        .get(class)
        .ok_or("Unknown native experience class")?;
    let star = runtime.required("class_star")?.number()?;
    let max = if current.base.is_some() {
        d.max_special
    } else {
        d.max_generic
    };
    if star >= 2. && star >= max {
        return Ok(None);
    }
    let p = match position {
        Some(p) => p,
        None => match runtime.required("turn_p0")? {
            Value::Vector(v)
                if v.len() == 2 && v.iter().all(|v| v.is_finite() && v.fract() == 0.) =>
            {
                [v[0] as i32, v[1] as i32]
            }
            _ => return Err("Invalid native turn-start experience position".into()),
        },
    };
    let p = if side == 0 {
        [11 - p[0], p[1]]
    } else {
        [p[0], 6 - p[1]]
    };
    let selected = if star > 1. && current.base.is_none() {
        // Universal tier2 learns its representative class anywhere, except GK.
        if class == "gk" && !(p == [11, 3] || p[0] == 10 && (2..=4).contains(&p[1])) {
            return Ok(None);
        }
        d.classes
            .get(current.exp.as_deref().ok_or("Missing universal XP class")?)
            .ok_or("Unknown universal XP class")?
    } else {
        if !(0..=11).contains(&p[0]) || !(-1..=7).contains(&p[1]) {
            return Ok(None);
        }
        let Some(class) = d.learning_columns[p[0] as usize][(p[1] + 1) as usize].as_deref() else {
            return Ok(None);
        };
        d.classes.get(class).ok_or("Unknown positional XP class")?
    };
    let campaign_id = identity.manage_id as usize;
    let mut campaign = roster
        .players
        .get(campaign_id)
        .ok_or("Missing experience campaign player")?
        .clone();
    if current.base.is_some() {
        if selected.base.is_none() {
            return Ok(None);
        }
        let learned = strings(campaign.required("class2")?)?;
        if !learned.contains(&selected.short.as_str()) {
            let first = learned
                .first()
                .ok_or("Missing first native specialist class")?;
            if !d
                .class_next
                .get(*first)
                .is_some_and(|v| v.contains(&selected.short))
            {
                return Ok(None);
            }
        }
    }
    if let Some(maxed) = runtime.member("maxed_exp") {
        if strings(maxed)?.contains(&selected.short.as_str()) {
            return Ok(None);
        }
    }
    let index = d
        .class_order
        .iter()
        .position(|v| v == &selected.short)
        .ok_or("Native class is not used for experience")?;
    let mut display = selected.short.clone();
    if star == 0. {
        if let Some(base) = &selected.base {
            display = base.clone();
        }
    } else {
        let xbase = selected.base.as_deref().unwrap_or(&selected.short);
        let man_base = current.base.as_deref().unwrap_or(&current.short);
        if current.base.is_none() && star > 1. {
            display = xbase.to_string();
        }
        if !d
            .compatible_basic
            .get(man_base)
            .is_some_and(|v| v.iter().any(|c| c == xbase))
        {
            return Ok(None);
        }
    }
    let award = d.awards.get(title).unwrap_or(&d.awards["default"]);
    let key = match success {
        0 if award.contains_key("fail") => "fail",
        2 if award.contains_key("success2") => "success2",
        _ => "success",
    };
    let mut amount = *award.get(key).ok_or("Missing native learning award")?;
    if runtime
        .required("tree")?
        .member("special_bonus")
        .is_some_and(Value::truthy)
    {
        amount *= d.special_bonus;
    }
    if runtime.required("role")?.text() == Some("gk") {
        amount *= d.gk_bonus;
    }
    amount = amount.ceil();
    if !matches!(title, "action_move" | "action_move_ball") {
        amount += optional(&runtime, "spec_bonus")?;
    }
    let mut experience = identity.class_exp.clone();
    let entry = experience
        .get_mut(index)
        .ok_or("Invalid native class experience vector")?;
    *entry += amount;
    if experience.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native class experience total".into());
    }
    runtime.put("class_exp", Value::Vector(experience.clone()))?;
    // Native compares against the actual class, though a universal player's
    // learning badge may store its basic display class and therefore reset.
    if runtime
        .member("learning")
        .and_then(|v| v.member("class"))
        .and_then(Value::text)
        == Some(selected.short.as_str())
    {
        runtime
            .member_mut("learning")
            .unwrap()
            .increment("value", amount)?;
    } else {
        runtime.put(
            "learning",
            Value::Object(vec![
                ("class".into(), Value::Text(display.clone())),
                ("value".into(), number(amount)?),
            ]),
        )?;
    }
    let mut revealed = false;
    if runtime.member("fake_param").is_some_and(Value::truthy) {
        campaign.increment("scouting_match", amount * d.scouting_match_action)?;
        if optional(&campaign, "scouting")? + optional(&campaign, "scouting_match")? >= 1. {
            runtime.put("fake_param", Value::Null)?;
            runtime.put("genius_f", campaign.required("genius")?.clone())?;
            revealed = true;
        }
    }
    let identity = &mut roster.active[slot];
    identity.class_exp = experience;
    identity.runtime.as_mut().unwrap().values = runtime.into();
    if revealed {
        identity.fake_parameters = None;
    }
    roster.players[campaign_id] = campaign;
    Ok(Some(Grant {
        class: selected.short.clone(),
        display_class: display,
        index,
        amount,
    }))
}
/// Unknown legacy mode is not treated as a captured native zero. Callers must
/// identify the incomplete capture in replay limits; native captures supply it.
pub fn experience(
    c: &mut Captured,
    id: u32,
    title: &str,
    success: u8,
    position: Option<[i32; 2]>,
) -> Result<Option<Grant>> {
    let Some(mode) = c.game.gain_class_exp else {
        return Ok(None);
    };
    if mode == 0. {
        return Ok(None);
    }
    let side = c
        .players
        .get(&id)
        .ok_or("Missing experience player context")?
        .team as usize;
    if side > 1 {
        return Err("Invalid native experience team".into());
    }
    let mut roster = c.restarts[side]
        .roster
        .clone()
        .ok_or("Missing native experience roster")?;
    let result = grant(&mut roster, id, mode, title, success, position, side)?;
    c.restarts[side].roster = Some(roster);
    Ok(result)
}
pub fn success(c: &mut Captured, id: u32, amount: f32) -> Result<()> {
    let side = c
        .players
        .get(&id)
        .ok_or("Missing success player context")?
        .team as usize;
    let Some(roster) = c.restarts[side].roster.as_mut() else {
        return Ok(());
    };
    let Some(man) = roster.active.iter_mut().find(|m| m.field_id == id) else {
        return Err("Missing native success player".into());
    };
    let total = man.success_count + amount;
    let value = number(total)?;
    if let Some(runtime) = man.runtime.as_mut() {
        runtime.values.put("success_count", value)?;
    }
    man.success_count = total;
    Ok(())
}
pub fn team_stat(c: &mut Captured, side: usize, key: &str, amount: f32) -> Result<()> {
    if let Some(fields) = c.restarts[side].field_counters.as_mut() {
        fields.increment(key, amount)?;
    }
    Ok(())
}
/// check_violation adds stoppage time; execute_violation clears both assist
/// chains and records the offending team's historical foul/penalty flags.
pub(crate) fn violation(c: &mut Captured, side: usize, penalty: bool) -> Result<()> {
    // Installed tactic/def/param.table time.violation_extra.
    if let Some(clock) = &mut c.turn_state { clock.duration_extra += 1.; }
    for restart in &mut c.restarts {
        if let Some(stats) = restart.roster.as_mut().and_then(|r| r.statistics.as_mut()) {
            stats.trace.delete("last_pass")?;
            stats.trace.delete("last_action_pass")?;
        }
    }
    if let Some(stats) = c.restarts[side].roster.as_mut().and_then(|r| r.statistics.as_mut()) {
        stats.trace.increment("violation", 1.)?;
        if penalty { stats.trace.increment("violation_penalti", 1.)?; }
    }
    Ok(())
}
/// execute_action records possession after acquire_ball and before setup_advance.
/// A goal retains the pre-reset holder here; loose balls count for neither side.
pub(crate) fn possession_tick(c: &mut Captured) -> Result<()> {
    for side in 0..2 {
        if c.restarts[side].ball_slot >= 0 {
            team_stat(c, side, "own_ball_count", 1.)?;
        }
    }
    Ok(())
}
/// field_action.log_kick, with the separate bonus consumption used by
/// ordinary shots, Cannon Shot and Olympic Kick. Cross headers and goal-entry
/// dribbles/feints log a shot without consuming that bonus.
pub(crate) fn kick(c: &mut Captured, side: usize, consume_bonus: bool) -> Result<()> {
    team_stat(c, side, "kick_count", 1.)?;
    if consume_bonus {
        if let Some(fields) = c.restarts[side].field_counters.as_mut() {
            if fields
                .member("bonus_kick")
                .map(Value::number)
                .transpose()?
                .is_some_and(|v| v != 0.)
            {
                fields.increment("bonus_kick", -1.)?;
            }
        }
    }
    Ok(())
}
pub(crate) fn player_stat(c: &mut Captured, id: u32, key: &str) -> Result<()> {
    let side = c
        .players
        .get(&id)
        .ok_or("Missing statistic player context")?
        .team as usize;
    if let Some(roster) = c.restarts[side].roster.as_mut() {
        let manage = roster
            .active
            .iter()
            .find(|m| m.field_id == id)
            .ok_or("Missing native statistic player")?
            .manage_id as usize;
        if let Some(stats) = roster.statistics.as_mut() {
            let stat = stats.player_mut(manage)?;
            if !matches!(stat, Value::Null) {
                stat.increment(key, 1.)?;
            }
        }
    }
    Ok(())
}
pub fn tackle(c: &mut Captured, id: u32) -> Result<()> {
    let side = c
        .players
        .get(&id)
        .ok_or("Missing statistic player context")?
        .team as usize;
    player_stat(c, id, "capture")?;
    team_stat(c, side, "capture_count", 1.)
}
/// score_save is conditional on the intended target being the defending gate;
/// goalkeeper weighting uses native skill2.gk, independently of tactical role.
pub fn save_score(c: &mut Captured, id: u32, target: [i32; 2]) -> Result<()> {
    let side = c
        .players
        .get(&id)
        .ok_or("Missing save player context")?
        .team as usize;
    if target != [if side == 0 { 0 } else { 11 }, 3] {
        return Ok(());
    }
    let Some(roster) = c.restarts[side].roster.as_ref() else {
        return Ok(());
    };
    let man = roster
        .active
        .iter()
        .find(|m| m.field_id == id)
        .ok_or("Missing native save player")?;
    let Some(runtime) = man.runtime.as_ref() else {
        return Ok(());
    };
    let goalkeeper = runtime
        .values
        .required("skill2")?
        .member("gk")
        .is_some_and(Value::truthy);
    success(
        c,
        id,
        if goalkeeper {
            rules().gk_save_score
        } else {
            rules().df_save_score
        },
    )
}
/// stat_save instead tests role and actual position. An outfield save or a
/// goalkeeper away from his goal is counted as a tackle by the native script.
pub fn save_stat(c: &mut Captured, id: u32, position: [i32; 2]) -> Result<()> {
    let man = c.players.get(&id).ok_or("Missing save player context")?;
    let side = man.team as usize;
    if man.role.as_deref() == Some("gk") && position == [if side == 0 { 0 } else { 11 }, 3] {
        player_stat(c, id, "save")?;
        team_stat(c, side, "save_count", 1.)
    } else {
        tackle(c, id)
    }
}
pub fn throw_score(key: &str) -> f32 {
    rules().throw_score[key]
}
pub fn cross_score(key: &str) -> f32 {
    rules().cross_score[key]
}
pub fn movement_energy(title: &str, diagonal: bool) -> f32 {
    rules().movement_energy[title][if diagonal { "d1" } else { "d0" }]
}
pub fn attribute_energy(key: &str) -> f32 {
    rules().attribute_energy[key]
}
pub fn trace_stat(c: &mut Captured, side: usize, key: &str, amount: f32) -> Result<()> {
    if let Some(stats) = c.restarts[side]
        .roster
        .as_mut()
        .and_then(|r| r.statistics.as_mut())
    {
        stats.trace.increment(key, amount)?;
    }
    Ok(())
}
pub fn long_pass_score(key: &str) -> f32 {
    rules().long_pass_score[key]
}
/// score_goal increments the scorer's team and rates the opposing SLOT0,
/// regardless of class or whether that player participated in the attempt.
pub fn goal(c: &mut Captured, id: u32, rate_goal: bool) -> Result<()> {
    let side = c.players.get(&id).ok_or("Missing native goal scorer")?.team as usize;
    uncredited_goal(c, side)?;
    if rate_goal {
        success(c, id, rules().goal_score)?;
    }
    let keeper = (1 - side) as u32 * 100 + 1;
    if c.players.contains_key(&keeper) {
        success(c, keeper, rules().gk_suffer_score)?;
    } else if c.restarts[1 - side].roster.is_some() {
        return Err("Missing native slot-zero goal defender".into());
    }
    Ok(())
}
/// Aerial score_self_goal differs from failed Feint's direct team increment:
/// it also penalizes the last-touch player and his own slot-zero keeper.
pub fn self_goal(c: &mut Captured, id: u32, rate_goal: bool) -> Result<()> {
    let side = c
        .players
        .get(&id)
        .ok_or("Missing native own-goal player")?
        .team as usize;
    uncredited_goal(c, 1 - side)?;
    if rate_goal {
        success(c, id, rules().self_goal_score)?;
    }
    let keeper = side as u32 * 100 + 1;
    if c.players.contains_key(&keeper) {
        success(c, keeper, rules().gk_suffer_score)?;
    } else if c.restarts[side].roster.is_some() {
        return Err("Missing native own-goal slot-zero keeper".into());
    }
    Ok(())
}
pub fn uncredited_goal(c: &mut Captured, side: usize) -> Result<()> {
    if let Some(roster) = c.restarts[side].roster.as_mut() {
        let score = roster.score + 1.;
        if !score.is_finite() {
            return Err("Invalid native goal total".into());
        }
        roster.score = score;
    }
    Ok(())
}
pub fn goal_stat(c: &mut Captured, id: u32) -> Result<()> {
    player_stat(c, id, "goal")
}
/// execute_action retains a flag once a team has been behind. It is neither
/// a current-score boolean nor reset when that team later equalizes.
pub(crate) fn record_score_lead(c: &mut Captured) -> Result<()> {
    let (Some(home), Some(away)) = (&c.restarts[0].roster, &c.restarts[1].roster) else { return Ok(()); };
    let losing = if home.score > away.score { Some(1) }
        else if away.score > home.score { Some(0) } else { None };
    if let Some(side) = losing {
        if let Some(statistics) = c.restarts[side].roster.as_mut().unwrap().statistics.as_mut() {
            statistics.trace.put("lose", Value::Number(1.))?;
        }
    }
    Ok(())
}
/// execute_action records info.score.attack in match_trace.score after the
/// stat_goal callback. This is distinct from player statistics and rating.
pub(crate) fn record_scorer(c: &mut Captured, side: usize, id: u32) -> Result<()> {
    if c.restarts.get(side).and_then(|r| r.roster.as_ref()).is_none() { return Ok(()); }
    // Deflections can leave the opposing last-touch player in info.score.attack.
    // Native still writes his manage_id into the attacking team's trace.
    let manage = c.restarts.iter().filter_map(|r| r.roster.as_ref())
        .flat_map(|r| &r.active).find(|m| m.field_id == id)
        .ok_or("Missing native trace scorer")?.manage_id;
    let roster = c.restarts[side].roster.as_mut().unwrap();
    if let Some(stats) = &mut roster.statistics {
        if stats.trace.member("score").is_none() {
            stats.trace.put("score", Value::Object(vec![]))?;
        }
        stats.trace.member_mut("score").unwrap().increment(&manage.to_string(), 1.)?;
    }
    Ok(())
}
/// The statistic/rating portion of crossing's stat_assist callback.
/// Its separate field_action.log_assist event is not a match_trace entry.
pub fn goal_pass(c: &mut Captured, id: u32) -> Result<()> {
    success(c, id, rules().goal_pass_score)?;
    player_stat(c, id, "pass")
}
/// execute_action retains the prior pass in a local, clears its trace entry,
/// and restores it only across native movement/swap/AM-feint/empty actions.
pub(crate) fn begin_pass_trace(c: &mut Captured, side: usize, action: &str) -> Result<Option<(Value, String)>> {
    let Some(stats) = c.restarts[side].roster.as_mut().and_then(|r| r.statistics.as_mut()) else { return Ok(None); };
    let passer = stats.trace.member("last_pass").cloned();
    let title = stats.trace.member("last_action_pass").and_then(Value::text).unwrap_or("").to_string();
    if !matches!(action, "dribble" | "move" | "swap" | "am_feint" | "end_turn") {
        stats.trace.delete("last_pass")?;
        stats.trace.delete("last_action_pass")?;
    }
    // Old synthetic fixtures used numeric placeholders, not native references.
    Ok(passer.filter(|v| matches!(v, Value::Object(_) | Value::Table(_))).map(|p| (p, title)))
}
/// Shared goal completion credits the captured passer, independently of the
/// scorer. Only native FW/MF capabilities receive the extra rating reward.
pub(crate) fn finish_pass_trace(c: &mut Captured, side: usize, passer: &(Value, String)) -> Result<()> {
    let manage = passer.0.required("manage_id")?.number()?;
    if manage < 0. || manage.fract() != 0. { return Err("Invalid native assist identity".into()); }
    let Some(roster) = c.restarts[side].roster.as_mut() else { return Ok(()); };
    if manage as usize >= roster.players.len() { return Err("Native assist identity outside squad".into()); }
    if let Some(stats) = &mut roster.statistics {
        let stat = stats.player_mut(manage as usize)?;
        if !matches!(stat, Value::Null) { stat.increment("pass", 1.)?; }
    }
    let rated = passer.0.member("skill2").is_some_and(|s| ["fw", "mf"].iter().any(|k| s.member(k).is_some_and(Value::truthy)));
    if rated {
        if let Some(id) = roster.active.iter().find(|m| m.manage_id as usize == manage as usize).map(|m| m.field_id) {
            success(c, id, if passer.1 == "action_throw_in" { rules().goal_throw_score } else { rules().goal_pass_score })?;
        }
    }
    Ok(())
}
/// Portable snapshot of the native field-player link recorded by action_pass.
/// Identity members retain native field-slot/manage IDs for subsequent readers.
pub fn remember_pass(c: &mut Captured, id: u32, title: &str) -> Result<()> {
    let side = c.players.get(&id).ok_or("Missing native passer")?.team as usize;
    if let Some(roster) = c.restarts[side].roster.as_mut() {
        let man = roster
            .active
            .iter()
            .find(|m| m.field_id == id)
            .ok_or("Missing native passer runtime")?;
        let runtime = man
            .runtime
            .as_ref()
            .ok_or("Missing native passer runtime")?
            .values
            .clone();
        if let Some(stats) = roster.statistics.as_mut() {
            stats.trace.put("last_pass", runtime.as_value().clone())?;
            stats
                .trace
                .put("last_action_pass", Value::Text(title.into()))?;
        }
    }
    Ok(())
}
/// append_exp consumes the transient learning badge; exp_list does so for
/// active team0 then team1. Accumulated class_exp itself is unaffected.
pub fn clear_learning(c: &mut Captured, id: Option<u32>) -> Result<()> {
    for restart in &mut c.restarts {
        if let Some(roster) = restart.roster.as_mut() {
            for man in &mut roster.active {
                if id.is_some_and(|id| id != man.field_id) {
                    continue;
                }
                if let Some(runtime) = man.runtime.as_mut() {
                    runtime.values.delete("learning")?;
                }
            }
        }
    }
    Ok(())
}
pub fn flank_score(key: &str) -> f32 {
    rules().flank_score[key]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Captured {
        let (mut c, _, _) = crate::field_match_reload::tests::fixture();
        c.game.gain_class_exp = Some(2.);
        c
    }
    #[test]
    fn native_assist_trace_survives_movement_but_is_consumed_by_the_shot() {
        let mut c = fixture();
        for v in &mut c.restarts[0].roster.as_mut().unwrap().statistics.as_mut().unwrap().players {
            *v = Value::Object(vec![]);
        }
        remember_pass(&mut c, 2, "action_pass").unwrap();
        assert!(begin_pass_trace(&mut c, 0, "dribble").unwrap().is_some());
        assert!(c.restarts[0].roster.as_ref().unwrap().statistics.as_ref().unwrap().trace.member("last_pass").is_some());
        let prior = begin_pass_trace(&mut c, 0, "precision").unwrap().unwrap();
        assert!(c.restarts[0].roster.as_ref().unwrap().statistics.as_ref().unwrap().trace.member("last_pass").is_none());
        finish_pass_trace(&mut c, 0, &prior).unwrap();
        assert_eq!(c.restarts[0].roster.as_ref().unwrap().statistics.as_ref().unwrap().players[1].required("pass").unwrap().number().unwrap(), 1.);
        assert!(begin_pass_trace(&mut c, 0, "power").unwrap().is_none());
        remember_pass(&mut c, 2, "action_pass").unwrap();
        begin_pass_trace(&mut c, 0, "hold").unwrap();
        assert!(begin_pass_trace(&mut c, 0, "precision").unwrap().is_none());
    }
    fn values(c: &mut Captured, id: u32) -> &mut Value {
        let side = c.players[&id].team as usize;
        &mut c.restarts[side]
            .roster
            .as_mut()
            .unwrap()
            .active
            .iter_mut()
            .find(|m| m.field_id == id)
            .unwrap()
            .runtime
            .as_mut()
            .unwrap()
            .values
    }
    fn campaign(c: &mut Captured, index: usize) -> &mut Value {
        &mut c.restarts[0].roster.as_mut().unwrap().players[index]
    }
    #[test]
    fn native_aerial_own_goal_penalties_accumulate_when_the_keeper_was_last_to_touch() {
        let (mut c, _) = crate::movement::tests::skill_progress_fixture("skill_far_pass", 2.);
        self_goal(&mut c, 101, true).unwrap();
        assert_eq!(c.restarts[0].roster.as_ref().unwrap().score, 1.);
        assert_eq!(
            c.restarts[1].roster.as_ref().unwrap().active[0].success_count,
            -2.
        );
        assert!(c.restarts[1]
            .roster
            .as_ref()
            .unwrap()
            .statistics
            .as_ref()
            .unwrap()
            .players[0]
            .member("goal")
            .is_none());
    }
    #[test]
    fn native_unrated_goal_still_penalizes_opponent_slot_zero_and_goal_stat_is_a_separate_callback()
    {
        let (mut c, _) = crate::movement::tests::skill_progress_fixture("skill_far_pass", 2.);
        goal(&mut c, 2, false).unwrap();
        let own = c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(own.score, 1.);
        assert_eq!(own.active[1].success_count, 0.);
        assert!(own.statistics.as_ref().unwrap().players[1]
            .member("goal")
            .is_none());
        assert_eq!(
            c.restarts[1].roster.as_ref().unwrap().active[0].success_count,
            -1.
        );
        goal_stat(&mut c, 2).unwrap();
        assert_eq!(
            c.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .statistics
                .as_ref()
                .unwrap()
                .players[1]
                .required("goal")
                .unwrap(),
            &Value::Number(1.)
        );
    }
    #[test]
    fn save_scoring_uses_gk_ability_while_save_statistics_use_role_and_physical_position() {
        for (gk_ability, gk_role, at_gate) in [
            (true, true, true),
            (true, false, true),
            (false, true, true),
            (true, true, false),
        ] {
            let (mut c, _) = crate::movement::tests::skill_progress_fixture("skill_far_pass", 2.);
            let id = if gk_ability { 101 } else { 103 };
            c.players.get_mut(&id).unwrap().role = Some(if gk_role { "gk" } else { "df" }.into());
            let position = if at_gate { [11, 3] } else { [10, 3] };
            save_score(&mut c, id, [10, 3]).unwrap();
            assert_eq!(
                c.restarts[1]
                    .roster
                    .as_ref()
                    .unwrap()
                    .active
                    .iter()
                    .find(|m| m.field_id == id)
                    .unwrap()
                    .success_count,
                0.
            );
            save_score(&mut c, id, [11, 3]).unwrap();
            save_stat(&mut c, id, position).unwrap();
            let side = &c.restarts[1];
            assert_eq!(
                side.roster
                    .as_ref()
                    .unwrap()
                    .active
                    .iter()
                    .find(|m| m.field_id == id)
                    .unwrap()
                    .success_count,
                if gk_ability { 1.5 } else { 1. }
            );
            let saved = gk_role && at_gate;
            assert_eq!(
                side.field_counters
                    .as_ref()
                    .unwrap()
                    .required("save_count")
                    .unwrap()
                    .number()
                    .unwrap(),
                if saved { 1. } else { 0. }
            );
            assert_eq!(
                side.field_counters
                    .as_ref()
                    .unwrap()
                    .required("capture_count")
                    .unwrap()
                    .number()
                    .unwrap(),
                if saved { 0. } else { 1. }
            );
        }
    }
    #[test]
    fn untrained_players_use_the_mirrored_learning_map_and_basic_players_obey_adjacent_role_limits()
    {
        let mut c = fixture();
        for (id, p) in [(2, vec![9., 0.]), (102, vec![2., 6.])] {
            values(&mut c, id)
                .put("class_star", Value::Number(0.))
                .unwrap();
            values(&mut c, id).put("turn_p0", Value::Vector(p)).unwrap();
            let g = experience(&mut c, id, "action_capture", 2, None)
                .unwrap()
                .unwrap();
            assert_eq!(
                (
                    g.class.as_str(),
                    g.display_class.as_str(),
                    g.index,
                    g.amount
                ),
                ("lf", "fw", 11, 5.)
            );
        }
        assert!(experience(&mut c, 2, "action_capture", 2, Some([0, 3]))
            .unwrap()
            .is_some());
        values(&mut c, 2)
            .put("class_star", Value::Number(1.))
            .unwrap();
        assert!(
            experience(&mut c, 2, "action_capture", 2, Some([0, 3]))
                .unwrap()
                .is_none(),
            "basic MF cannot train as GK"
        );
        assert!(experience(&mut c, 2, "action_capture", 2, Some([12, 3]))
            .unwrap()
            .is_none());
    }
    #[test]
    fn goalkeeper_uses_turn_start_then_doubles_and_rounds_before_specialization_bonus() {
        let mut c = fixture();
        values(&mut c, 1)
            .member_mut("tree")
            .unwrap()
            .put("special_bonus", Value::Number(2.))
            .unwrap();
        values(&mut c, 1)
            .put("spec_bonus", Value::Number(0.25))
            .unwrap();
        c.players.get_mut(&1).unwrap().position = [6, 6];
        let g = experience(&mut c, 1, "action_capture", 2, None)
            .unwrap()
            .unwrap();
        assert_eq!((g.class.as_str(), g.index, g.amount), ("gk", 0, 15.25));
        assert!(experience(&mut c, 1, "action_capture", 2, Some([2, 3]))
            .unwrap()
            .is_none());
        let g = experience(&mut c, 1, "action_move", 2, None)
            .unwrap()
            .unwrap();
        assert_eq!(
            g.amount, 3.,
            "missing success2 falls back to success; move excludes spec_bonus"
        );
        let badge = values(&mut c, 1).required("learning").unwrap();
        assert_eq!(badge.required("value").unwrap().number().unwrap(), 18.25);
    }
    #[test]
    fn specialist_eligibility_uses_first_learned_class_or_an_already_learned_class() {
        let mut c = fixture();
        values(&mut c, 2)
            .put("class", Value::Text("rm".into()))
            .unwrap();
        values(&mut c, 2)
            .put("turn_p0", Value::Vector(vec![6., 3.]))
            .unwrap(); // normalized5,3 = AM
        campaign(&mut c, 1)
            .put(
                "class2",
                Value::Object(vec![
                    ("a".into(), Value::Text("cd".into())),
                    ("b".into(), Value::Text("rm".into())),
                ]),
            )
            .unwrap();
        assert!(
            experience(&mut c, 2, "action_capture", 2, None)
                .unwrap()
                .is_none(),
            "RM's neighbours do not replace first-learned CD's neighbours"
        );
        campaign(&mut c, 1)
            .member_mut("class2")
            .unwrap()
            .put("c", Value::Text("am".into()))
            .unwrap();
        let g = experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .unwrap();
        assert_eq!(g.class, "am");
        assert_eq!(g.amount, 5.);
        values(&mut c, 2)
            .put(
                "maxed_exp",
                Value::Object(vec![("a".into(), Value::Text("am".into()))]),
            )
            .unwrap();
        assert!(experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .is_none());
    }
    #[test]
    fn competition_profile_and_class_caps_are_separate_from_success_scores() {
        let mut c = fixture();
        c.game.gain_class_exp = Some(1.);
        c.restarts[0].roster.as_mut().unwrap().profile = false;
        assert!(experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .is_none());
        success(&mut c, 2, 0.5).unwrap();
        assert_eq!(
            c.restarts[0].roster.as_ref().unwrap().active[1].success_count,
            0.5
        );
        c.game.gain_class_exp = Some(2.);
        assert!(experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .is_some());
        values(&mut c, 2)
            .put("class_star", Value::Number(18.))
            .unwrap();
        assert!(experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .is_none());
        c.game.gain_class_exp = Some(0.);
        c.restarts[0].roster = None;
        assert!(experience(&mut c, 2, "action_capture", 2, None)
            .unwrap()
            .is_none());
    }
    #[test]
    fn scouting_reveal_and_native_universal_badge_reset_follow_the_actual_class_comparison() {
        let mut c = fixture();
        values(&mut c, 2)
            .put(
                "fake_param",
                Value::Object(vec![("marker".into(), Value::Number(1.))]),
            )
            .unwrap();
        campaign(&mut c, 1)
            .put("scouting", Value::Number(0.95))
            .unwrap();
        experience(&mut c, 2, "action_capture", 2, None).unwrap();
        assert!(matches!(
            values(&mut c, 2).required("fake_param").unwrap(),
            Value::Null
        ));
        assert_eq!(
            values(&mut c, 2).required("genius_f").unwrap().clone(),
            campaign(&mut c, 1).required("genius").unwrap().clone()
        );
        experience(&mut c, 2, "action_capture", 0, None).unwrap();
        let badge = values(&mut c, 2).required("learning").unwrap();
        assert_eq!(badge.required("class").unwrap().text(), Some("mf"));
        assert_eq!(
            badge.required("value").unwrap().number().unwrap(),
            2.,
            "comparison with CM resets the badge stored as MF"
        );
        assert_eq!(
            c.restarts[0].roster.as_ref().unwrap().active[1].class_exp[6],
            7.
        );
    }
    #[test]
    fn invalid_experience_vector_rolls_back_all_progress_and_scouting() {
        let mut c = fixture();
        c.restarts[0].roster.as_mut().unwrap().active[1].class_exp = vec![0.; 4];
        let original = serde_json::to_value(&c).unwrap();
        assert!(experience(&mut c, 2, "action_capture", 2, None)
            .unwrap_err()
            .contains("experience vector"));
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
    }
}
