//! Installed action.script check_violation/check_card and simulation.insertTrauma.
//! This is a shared contact resolver; callers supply the exact contact location,
//! current match/campaign context, and the separate campaign random source.
use crate::{draw_forecast::Snapshot, format::Result};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub(crate) const ABILITY_REFRESH_FIELDS:[&str;9]=[
    "base", "nation_skill", "class", "team", "p", "skill", "skill2", "talent", "skill_info",
];

fn data() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/discipline.json")).unwrap())
}
fn number(v: &serde_json::Value) -> f32 {
    v.as_f64().unwrap_or(0.) as f32
}
fn is_false(value:&bool)->bool {!*value}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    pub profile: bool,
    pub human_local_uncontrolled: bool,
    pub injury_recovery_count: u32,
    pub injured_count: u32,
    pub trauma_age: f32,
    pub ironman: bool,
    pub national_team: bool,
    pub instant_energy: bool,
    pub remaining_days: f32,
    pub medic_bonus: f32,
    pub massagist_bonus: f32,
    pub red_cards: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Context {
    pub teams: [Team; 2],
    pub duration: f32,
    pub action_duration: f32,
    /// Possession at the beginning of the turn; -1 means a loose ball.
    pub ball_team_turn: i8,
    #[serde(default)]
    pub gain_class_exp: Option<f32>,
    pub injuries_enabled: bool,
    pub injury_limit: Option<u32>,
    pub easy_start: bool,
    pub difficult_start: bool,
    pub objective: Option<String>,
    pub force_foul: bool,
    pub force_injury: bool,
    pub force_card: u8,
    pub tutorial_foul: i8,
    pub tutorial_injury: i8,
    #[serde(default)]
    pub tutorial_offside: i8,
    #[serde(default,skip_serializing_if="is_false")]
    pub tutorial_delay_exempt: bool,
}
impl Default for Context {
    fn default() -> Self {
        Self {
            teams: Default::default(),
            duration: 0.,
            action_duration: 2.,
            ball_team_turn: 0,
            gain_class_exp: None,
            injuries_enabled: true,
            injury_limit: None,
            easy_start: false,
            difficult_start: false,
            objective: None,
            force_foul: false,
            force_injury: false,
            force_card: 0,
            tutorial_foul: 0,
            tutorial_injury: 0,
            tutorial_offside: 0,
            tutorial_delay_exempt: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Execution cache derived from the retained runtime, never an inferred
    /// learned rank. Rebuilt at native update_man boundaries only.
    #[serde(skip)]
    pub ability_state: Option<crate::roster::Value>,
    #[serde(skip)]
    pub pressing_cache_known: bool,
    pub id: u32,
    pub team: u8,
    pub position: [i32; 2],
    pub energy: f32,
    /// Native card0: accumulated card risk, distinct from a displayed yellow card.
    pub card_risk: f32,
    pub card: u8,
    pub action_violation: f32,
    pub stamina_card: bool,
    pub stamina_trauma: bool,
    pub control_patch: bool,
    pub rainbow_feint: bool,
    pub cannon_shot: bool,
    pub centre_forward: bool,
    pub injured: bool,
    pub recovery_days: f32,
    /// Native `on == 0` disables another action, but does not remove a player.
    pub unavailable: bool,
    pub offside: bool,
    pub reject_ball: bool,
    pub role: Option<String>,
    /// Native global energy cost (weather/nationality patches), once per action.
    pub action_energy: Option<f32>,
    /// Native per-entry energy discount, applied after action-duration scaling.
    pub energy_bonus: f32,
    pub movement_blocked: bool,
    pub pressing_move_energy: f32,
    /// Extra displayed Defence supplied by check_capture_mate (native strong capture).
    pub capture_bonus: f64,
    pub luck_bonus: i32,
    /// Native meter and grant settings; absent in older independent scenarios.
    pub sporting_anger: Option<crate::sporting_anger::State>,
    pub weak_skill: i32,
    pub is_presser: bool,
    pub wall: bool,
    pub base_attributes: Option<[f64; 4]>,
    /// Action patches applied after the ordinary energy/weather modifiers.
    pub attribute_additions: [f64; 4],
    pub nutmeg_actions: u8,
    pub start_position: Option<[i32; 2]>,
    /// Native pre-patch pipeline, retaining values lost by the final minimum clamp.
    pub attribute_model: Option<crate::match_attributes::NativeAttributes>,
    pub native_patches: Option<Vec<crate::match_attributes::Patch>>,
    pub skill_baseline: Option<crate::skill_state::Baseline>,
    pub enhanced_pressing: bool,
    pub enhanced_control: bool,
    pub nice_pass_nation: bool,
    pub nice_lofted_pass_nation: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Restart {
    #[serde(default)]
    pub penalty_statistics_known: bool,
    #[serde(default)]
    pub penalty_statistics: Option<crate::roster::Value>,
    #[serde(default)]
    pub corner_cover: Option<Vec<crate::restart_decisions::CoverRecord>>,
    #[serde(default)]
    pub field_counters: Option<crate::roster::Value>,
    #[serde(default)]
    pub pressing: Option<Vec<crate::pressing::Record>>,
    #[serde(default)]
    pub roster: Option<crate::roster::Capture>,
    #[serde(default)]
    pub support: Option<crate::possession_support::Support>,
    pub throw_in: bool,
    pub corner: bool,
    pub free_kick: bool,
    #[serde(default)]
    pub goal_kick: bool,
    #[serde(default)]
    pub trick_used: Option<u32>,
    #[serde(default)]
    pub capture_gk_used: Option<bool>,
    pub turns_remaining: f32,
    pub ball_slot: i32,
    #[serde(default)]
    pub first_move: bool,
    #[serde(default)]
    pub setup: Option<crate::arrangements::Setup>,
    #[serde(default)]
    pub phase: Option<crate::arrangements::Phase>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Captured {
    /// Native game_type.use_wait; unknown legacy captures cannot enable kick-away.
    #[serde(default)]
    pub use_wait: Option<bool>,
    /// Source-audited penalty manager publish/apply behavior; None is unknown.
    #[serde(default)]
    pub penalty_manager_dispatch: Option<bool>,
    /// Actual manager-access flag from the planning UI; absent in legacy captures.
    #[serde(default)]
    pub manual_changes_allowed: Option<bool>,
    /// Present only when native clock and action-point state were captured.
    #[serde(default)]
    pub turn_state: Option<TurnState>,
    pub campaign_generator: crate::draw_forecast::Generator,
    pub game: Context,
    pub players: std::collections::BTreeMap<u32, Player>,
    pub restarts: [Restart; 2],
    pub ball_hand: bool,
    pub ball_head: bool,
    #[serde(default)]
    pub ball_reflect: Option<[i32; 2]>,
    pub ball_position: [i32; 2],
    #[serde(default)]
    pub walls: [Vec<[i32; 2]>; 2],
    #[serde(default)]
    pub wall_members: [Vec<WallMember>; 2],
}
impl Captured {
    /// Native team.ball stores the local field slot independently of a penalty
    /// panel's taker. Reload can leave has_ball stale until update_man runs.
    pub fn retained_ball_owner(&self)->Option<u32> {
        self.restarts.iter().enumerate().find_map(|(team,r)| {
            (0..=10).contains(&r.ball_slot).then(||team as u32*100+r.ball_slot as u32+1)
        })
    }
    pub(crate) fn prepare_ability_refresh(&mut self) -> Result<()> {
        use crate::roster::Value;
        for restart in &self.restarts {
            let Some(roster) = &restart.roster else { continue; };
            for man in &roster.active {
                let Some(runtime) = &man.runtime else { continue; };
                let Some(player) = self.players.get_mut(&man.field_id) else { continue; };
                if player.ability_state.is_none() {
                    let mut fields = vec![];
                    for key in ABILITY_REFRESH_FIELDS {
                        fields.push((key.into(), runtime.values.required(key)?.clone()));
                    }
                    player.ability_state = Some(Value::Object(fields));
                }
            }
        }
        Ok(())
    }
    /// The campaign roster keeps stable manage/link identities while scene IDs
    /// identify current field objects. Copy projected field state before a
    /// campaign save or reload; never replace it with the original capture.
    pub fn synchronize_roster(&mut self, scene: &crate::play_calculator::Scene) -> Result<()> {
        let mut updates = vec![];
        let mut reload_updates = vec![];
        let mut seen = std::collections::BTreeSet::new();
        for side in 0..2 {
            let Some(roster) = &self.restarts[side].roster else {
                continue;
            };
            if roster.reload.is_some() {
                let ball = self.restarts[side].ball_slot;
                let kickoff = self.restarts[side]
                    .setup
                    .as_ref()
                    .map(|s| s.kickoff_slot as usize);
                if !(-1..=10).contains(&ball) || kickoff.is_some_and(|s| s > 10) {
                    return Err("Invalid projected native reload ball slot".into());
                }
                reload_updates.push((side, ball, kickoff));
            }
            for (slot, identity) in roster.active.iter().enumerate() {
                if !seen.insert(identity.field_id) {
                    return Err("Duplicate native roster field identity".into());
                }
                let player = scene
                    .players
                    .iter()
                    .find(|p| p.id == identity.field_id)
                    .ok_or("Missing projected roster player")?;
                let native = self
                    .players
                    .get(&identity.field_id)
                    .ok_or("Missing native roster player")?;
                if player.team as usize != side
                    || native.team as usize != side
                    || !player.energy.is_finite()
                    || !(0. ..=100.).contains(&player.energy)
                {
                    return Err("Inconsistent projected roster player".into());
                }
                let runtime = identity.runtime.as_ref().map(|runtime| {
                    crate::field_projection::synchronized(
                        runtime,
                        identity,
                        player,
                        native,
                        &scene.weather,
                        scene.genius_factor,
                    )
                }).transpose()?;
                updates.push((
                    side,
                    slot,
                    identity.field_id,
                    player.energy as f32,
                    [player.x, player.y],
                    native.card,
                    native.injured,
                    native.start_position,
                    runtime,
                ));
            }
        }
        // Stage every lookup/validation first so a malformed second team cannot
        // leave half of the context updated.
        for (side, slot, id, energy, position, card, injured, start_position, runtime) in updates {
            let identity = &mut self.restarts[side].roster.as_mut().unwrap().active[slot];
            identity.energy = energy;
            identity.position = position;
            identity.card = card;
            identity.injured = injured;
            identity.start_position = start_position;
            identity.runtime = runtime;
            let native = self.players.get_mut(&id).unwrap();
            native.energy = energy;
            native.position = position;
        }
        for (side, ball, kickoff) in reload_updates {
            let reload = self.restarts[side]
                .roster
                .as_mut()
                .unwrap()
                .reload
                .as_mut()
                .unwrap();
            reload.ball_slot = ball;
            if let Some(kickoff) = kickoff {
                reload.first_kicker_slot = kickoff;
            }
        }
        // Native statistics retain a field-player reference, not a value copy.
        // Refresh it by campaign identity: a field slot can be reused by a
        // substitute while the original passer remains in changed/disabled.
        for restart in &mut self.restarts {
            let Some(roster) = &mut restart.roster else { continue; };
            let passer = roster.statistics.as_ref()
                .and_then(|s| s.trace.member("last_pass"))
                .and_then(|v| Some((v.member("manage_id")?.clone(), v.member("link_id")?.clone())));
            if let Some((manage, link)) = passer {
                let current = roster.active.iter().chain(&roster.changed).chain(&roster.disabled)
                    .filter_map(|m| m.runtime.as_ref())
                    .find(|r| r.values.member("manage_id") == Some(&manage)
                        && r.values.member("link_id") == Some(&link))
                    .map(|r| r.values.clone());
                if let Some(current) = current {
                    roster.statistics.as_mut().unwrap().trace.put("last_pass", current.as_value().clone())?;
                }
            }
        }
        Ok(())
    }
    /// Turn ownership comes from action points, independently of possession.
    pub fn active_team(&self) -> u8 {
        match (
            self.restarts[0].turns_remaining > 0.,
            self.restarts[1].turns_remaining > 0.,
        ) {
            (true, false) => 0,
            (false, true) => 1,
            _ => u8::from(self.game.ball_team_turn == 1),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TurnState {
    #[serde(default)]
    pub duration_base: f32,
    pub max_duration: f32,
    pub duration_extra: f32,
    pub duration_extra_locked: bool,
    pub period: u8,
    pub actions_per_turn: u32,
    pub ball_age: u32,
    pub skip: [bool; 2],
    pub extra_points: [u32; 2],
    pub restart_active: bool,
    pub terminated: bool,
}
impl TurnState {
    pub fn validate(&self) -> Result<()> {
        if !self.duration_base.is_finite()
            || !(0. ..=1000.).contains(&self.duration_base)
            || !self.max_duration.is_finite()
            || !(0. ..=1000.).contains(&self.max_duration)
            || !self.duration_extra.is_finite()
            || !(0. ..=1000.).contains(&self.duration_extra)
            || self.period > 2
            || !(1..=1000).contains(&self.actions_per_turn)
            || self.ball_age > 1000000
            || self.extra_points.iter().any(|p| *p > 1000000)
        {
            return Err("Invalid captured native turn state".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WallMember {
    pub player: u32,
    pub position: [i32; 2],
}

pub fn staff_bonus(staff: &str, rank: usize) -> Result<f32> {
    data()
        .get(staff)
        .and_then(|v| v.as_array())
        .and_then(|v| v.get(rank))
        .map(|v| number(&v["bonus"]))
        .ok_or_else(|| "Unsupported native medical staff rank".into())
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub kind: String,
    pub chance: f32,
    pub roll: f32,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Resolution {
    pub foul: bool,
    pub injured: bool,
    pub recovery_days: Option<f32>,
    /// Injury duration before the AI campaign's rdays offset.
    pub injury_duration: Option<f32>,
    /// Campaign-only energy reset; field energy is preserved until reload.
    pub injury_energy: Option<f32>,
    pub card: u8,
    pub second_yellow: bool,
    pub suspension: f32,
    pub restart: String,
    pub checks: Vec<Check>,
}

fn direction(offender: &Player, victim: &Player) -> &'static str {
    let dx = (victim.position[0] - offender.position[0]).signum()
        * if offender.team == 0 { 1 } else { -1 };
    let dy = victim.position[1] - offender.position[1];
    match (dx, dy == 0) {
        (-1, true) => "r0",
        (-1, false) => "r1",
        (1, true) => "f0",
        (1, false) => "f1",
        _ => "s",
    }
}
fn action_value(table: &serde_json::Value, team: &Team, title: &str) -> f32 {
    let key = if team.human_local_uncontrolled && team.injury_recovery_count >= 3 {
        "action_sim2"
    } else {
        "action"
    };
    number(&table[key][title])
}
fn protected(ctx: &Context, victim: &Player) -> bool {
    ctx.teams[victim.team as usize].profile
        && match ctx.objective.as_deref() {
            Some("goal_1") => victim.rainbow_feint,
            Some("goal_2") => victim.cannon_shot,
            Some("goal_3") => victim.centre_forward,
            _ => false,
        }
}

/// One native contact check. `movement` is action_param.type == "mvball";
/// those calls have already qualified as a foul in the movement action and
/// deliberately bypass the general foul probability draw.
/// `campaign_unit` supplies FloatRnd(1) from the independent campaign stream.
pub fn resolve(
    ctx: &mut Context,
    offender: &mut Player,
    victim: &mut Player,
    title: &str,
    movement: bool,
    gate_zone: Option<f32>,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
    campaign_unit: &mut dyn FnMut() -> Result<f32>,
) -> Result<Resolution> {
    resolve_impl(ctx, offender, victim, title, movement, gate_zone, rng, raw, campaign_unit, false)
}
/// action_capture_execute can resolve both map references to the same object.
/// Injury writes and card writes touch disjoint fields; preserve both rather
/// than letting the second cloned participant overwrite the first one's card.
pub(crate) fn resolve_self_capture(
    ctx: &mut Context, player: &mut Player, rng: &mut Snapshot,
    raw: &mut Vec<u32>, campaign_unit: &mut dyn FnMut() -> Result<f32>,
) -> Result<Resolution> {
    if !cfg!(feature="native-opposing-occupancy") {
        return Err("Native self-capture requires opposing occupancy".into());
    }
    let mut victim = player.clone();
    let result = resolve_impl(ctx, player, &mut victim, "action_capture", false, None,
        rng, raw, campaign_unit, true)?;
    player.injured = victim.injured;
    player.recovery_days = victim.recovery_days;
    Ok(result)
}
fn resolve_impl(
    ctx: &mut Context, offender: &mut Player, victim: &mut Player,
    title: &str, movement: bool, gate_zone: Option<f32>, rng: &mut Snapshot,
    raw: &mut Vec<u32>, campaign_unit: &mut dyn FnMut() -> Result<f32>, self_capture: bool,
) -> Result<Resolution> {
    if offender.team > 1
        || victim.team > 1
        || (offender.team == victim.team && !(self_capture && offender.id == victim.id))
        || !(-1..=1).contains(&ctx.ball_team_turn)
        || ctx.force_card > 2
        || [
            offender.energy,
            victim.energy,
            offender.card_risk,
            offender.action_violation,
            ctx.duration,
            ctx.action_duration,
        ]
        .iter()
        .any(|x| !x.is_finite())
        || !(0..12).contains(&victim.position[0])
        || !(0..7).contains(&victim.position[1])
    {
        return Err("Invalid native contact context".into());
    }
    let d = data();
    let mut out = Resolution::default();
    if ctx.tutorial_foul == -1 || (!movement && ctx.duration >= number(&d["violation_duration"])) {
        return Ok(out);
    }
    let own_goal = if offender.team == 0 { 0 } else { 11 };
    let inner = if offender.team == 0 { 1 } else { 10 };
    let penalty = victim.position[0] == inner && (2..=4).contains(&victim.position[1]);
    let dir = direction(offender, victim);
    if !movement {
        let table = &d["violation"];
        let mut chance = (number(&table["base"]) - offender.energy.trunc() - victim.energy.trunc()
            + action_value(table, &ctx.teams[offender.team as usize], title)
            + offender.action_violation)
            .max(0.);
        if penalty {
            chance += gate_zone.unwrap_or(number(&table["gate_zone"]));
        }
        chance += number(&table["direction"][dir]);
        let mut rate = 1.;
        for entry in d["violation_rate"].as_array().unwrap() {
            rate = number(&entry["rate"]);
            if ctx.action_duration >= number(&entry["action_duration"]) {
                break;
            }
        }
        chance = crate::native_math::round(chance * rate);
        let roll = rng.float(100., raw);
        out.checks.push(Check {
            kind: "Foul".into(),
            chance,
            roll,
        });
        if roll > chance && !(ctx.force_foul || ctx.tutorial_foul == 1 || ctx.tutorial_injury == 1)
        {
            return Ok(out);
        }
    }
    out.foul = true;
    let ot = offender.team as usize;
    let vt = victim.team as usize;
    let forced = ctx.force_injury || ctx.tutorial_injury == 1;
    let can_injure = ctx.injuries_enabled
        && !d["trauma"]["action"][title].is_null()
        && !ctx.teams[vt].ironman
        && !ctx
            .injury_limit
            .is_some_and(|limit| ctx.teams[ot].injured_count >= limit)
        && ctx.tutorial_injury != -1
        && (ctx.ball_team_turn != offender.team as i8 || forced);
    if can_injure {
        let table = &d["trauma"];
        let mut chance = number(&table["base"]) - victim.energy.trunc()
            + number(&table["direction"][dir])
            + action_value(table, &ctx.teams[vt], title);
        if victim.control_patch {
            chance += number(&table["control"]);
        }
        let next = if ctx.difficult_start {
            "next_hard"
        } else if ctx.easy_start {
            "next_easy"
        } else {
            "next"
        };
        let team = &ctx.teams[ot];
        chance += number(&table[next]) * team.injury_recovery_count as f32;
        if team.injury_recovery_count == 0 && (team.trauma_age == 0. || team.trauma_age >= 6.) {
            chance += number(&table["first"]);
        }
        chance = chance.max(0.);
        if protected(ctx, victim) {
            chance = 0.;
        }
        if chance != 0. {
            if victim.stamina_trauma {
                chance *= 1. - number(&d["stamina"]["stamina_trauma"]["value"]);
            }
            chance = (chance - ctx.teams[vt].massagist_bonus).max(0.);
        }
        let roll = rng.float(100., raw);
        out.checks.push(Check {
            kind: "Injury".into(),
            chance,
            roll,
        });
        if roll < chance || forced {
            let unit = campaign_unit()?;
            if !unit.is_finite() || !(0. ..=1.).contains(&unit) {
                return Err("Invalid campaign injury random value".into());
            }
            let team = &ctx.teams[vt];
            let p = &d["injury"];
            let min = number(&p["recoverDaysMin"]);
            let medic = if team.national_team {
                number(&d["medic"].as_array().unwrap().last().unwrap()["bonus"])
            } else {
                team.medic_bonus
            };
            let mut max = number(&p["recoverDaysMax"]) - medic;
            if max < 0. {
                max = min;
            }
            let f = (unit as f64).powf(number(&p["recoverSkew"]) as f64) as f32;
            let duration = (min + (max - min) * f).trunc();
            let days = if team.profile {
                duration
            } else {
                duration + team.remaining_days
            };
            let instant_energy = team.instant_energy;
            if !victim.injured {
                ctx.teams[vt].injured_count += 1;
            }
            if victim.recovery_days == 0. && days != 0. {
                ctx.teams[vt].injury_recovery_count += 1;
            }
            victim.injured = true;
            victim.recovery_days = days;
            if !instant_energy {
                out.injury_energy = Some(number(&p["energy"]));
            }
            out.injured = true;
            out.recovery_days = Some(days);
            out.injury_duration = Some(duration);
        }
    }
    // check_card evaluates red first, and writes card0 before trying yellow.
    // Yellow therefore starts with the updated red-card accumulator.
    for (table_name, red) in [("card2", true), ("card", false)] {
        let table = &d[table_name];
        if table["action"][title].is_null() {
            continue;
        }
        let distance = (own_goal - victim.position[0]).unsigned_abs() as usize;
        let mut chance = (offender.card_risk
            + number(&table["range"][distance])
            + if out.injured {
                number(&table["trauma"])
            } else {
                0.
            }
            + number(&table["direction"][dir])
            + action_value(table, &ctx.teams[ot], title))
        .max(0.);
        if chance != 0. && offender.stamina_card {
            chance *= if red {
                1. - number(&d["stamina"]["stamina_card"]["value"])
            } else {
                0.5
            };
        }
        let roll = rng.float(100., raw);
        out.checks.push(Check {
            kind: if red { "Red card" } else { "Yellow card" }.into(),
            chance,
            roll,
        });
        if roll < chance || ctx.force_card == if red { 2 } else { 1 } {
            out.second_yellow = !red && offender.card != 0;
            offender.card = if red || out.second_yellow { 2 } else { 1 };
            out.card = offender.card;
            offender.card_risk = 0.;
            out.suspension = if red {
                let key = match (title, dir) {
                    ("action_capture", "r0") => "capture_r0",
                    ("action_hard_tackle", _) => "hard_tackle",
                    ("skill_roll_up", "r0") => "roll_up_r0",
                    ("skill_roll_up", _) => "roll_up",
                    _ => "other",
                };
                // Native initializes recovery to zero, not the table's 'other'.
                if key == "other" {
                    0.
                } else {
                    number(&table["recover"][key])
                }
            } else if out.second_yellow {
                number(&table["recover"]["x2_match"])
            } else {
                0.
            };
            if offender.card == 2 {
                ctx.teams[ot].red_cards += 1;
            }
            break;
        }
        offender.card_risk = chance;
    }
    out.restart = if ctx.teams[ot].red_cards >= number(&d["tech_stop"]["red_card"]) as u32 {
        "Technical stoppage"
    } else if penalty {
        "Penalty"
    } else {
        "Free kick"
    }
    .into();
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[cfg(feature="native-opposing-occupancy")]
    #[test]
    fn self_capture_preserves_both_injury_and_card_writes_on_one_native_player() {
        let mut player = Player { id: 102, team: 1, position: [8, 3], energy: 100., ..Default::default() };
        let mut ctx = Context {force_foul:true,force_injury:true,force_card:2,..Default::default()};
        let mut rng=snapshot(); let mut raw=vec![];
        let mut other=player.clone();
        assert!(resolve(&mut ctx,&mut player,&mut other,"action_capture",false,None,
            &mut rng,&mut raw,&mut ||Ok(0.5)).is_err());
        assert!(raw.is_empty());
        let result=resolve_self_capture(&mut ctx,&mut player,&mut rng,&mut raw,&mut ||Ok(0.5)).unwrap();
        assert!(result.foul && result.injured);
        assert_eq!(result.card,2);
        assert!(player.injured);
        assert_eq!(player.recovery_days,result.recovery_days.unwrap());
        assert_eq!(player.card,2);
        assert_eq!(ctx.teams[1].red_cards,1);
        assert_eq!(ctx.teams[1].injured_count,1);
        assert_eq!(result.checks.iter().map(|v|v.kind.as_str()).collect::<Vec<_>>(),["Foul","Injury","Red card"]);
    }
    #[test]
    fn late_projection_failure_keeps_both_rosters_and_native_players_unchanged() {
        let (mut context,mut scene,_)=crate::field_match_reload::tests::fixture();
        scene.players[0].energy=73.;
        let last=context.restarts[1].roster.as_ref().unwrap().active.last().unwrap().field_id;
        context.players.get_mut(&last).unwrap().role=None;
        let before=serde_json::to_value(&context).unwrap();
        let scene_before=serde_json::to_value(&scene).unwrap();
        let error=context.synchronize_roster(&scene).unwrap_err();
        assert!(error.contains("role"),"{error}");
        assert_eq!(serde_json::to_value(&context).unwrap(),before);
        assert_eq!(serde_json::to_value(&scene).unwrap(),scene_before);
    }
    use super::*;
    fn snapshot() -> Snapshot {
        serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap()
    }
    fn pair() -> (Player, Player) {
        (
            Player {
                id: 1,
                team: 0,
                position: [5, 3],
                energy: 100.,
                ..Default::default()
            },
            Player {
                id: 2,
                team: 1,
                position: [4, 3],
                energy: 100.,
                ..Default::default()
            },
        )
    }
    #[test]
    fn minute_fifty_cutoff_excludes_contact_without_consuming_a_value() {
        let (mut a, mut b) = pair();
        let mut rng = snapshot();
        let mut raw = vec![];
        let r = resolve(
            &mut Context {
                duration: 50.,
                force_foul: true,
                ..Default::default()
            },
            &mut a,
            &mut b,
            "action_capture",
            false,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!("no duration draw"),
        )
        .unwrap();
        assert!(!r.foul);
        assert!(raw.is_empty());
        assert_eq!(rng.generator.index, 5);
    }
    #[test]
    fn foul_chance_uses_native_float_half_addition_before_floor() {
        let (mut a, mut b) = pair();
        a.position = [4, 3];
        b.position = [5, 3];
        a.energy = 80.;
        b.energy = 90.;
        // Base minus truncated energies plus the capture modifier is zero.
        // The remaining value is immediately below 0.5, but the native
        // builtin's float addition of 0.5 rounds it to exactly 1.0.
        a.action_violation = f32::from_bits(0x3effffff);
        let mut rng = snapshot();
        let mut raw = vec![];
        let r = resolve(
            &mut Context::default(),
            &mut a,
            &mut b,
            "action_capture",
            false,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!("no injury draw"),
        )
        .unwrap();
        assert_eq!(r.checks[0].kind, "Foul");
        assert_eq!(r.checks[0].chance, 1.);
        assert!(!r.foul);
        assert_eq!(raw.len(), 1);
        assert_eq!(rng.generator.index, 6);
    }
    #[test]
    fn movement_skips_foul_draw_and_unsupported_contact_skips_cards() {
        let (mut a, mut b) = pair();
        let mut rng = snapshot();
        let mut raw = vec![];
        let r = resolve(
            &mut Context::default(),
            &mut a,
            &mut b,
            "flank_capture",
            true,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!("no duration draw"),
        )
        .unwrap();
        assert!(r.foul);
        assert!(r.checks.is_empty());
        assert!(raw.is_empty());
        assert_eq!(r.restart, "Free kick");
    }
    #[test]
    fn injury_uses_separate_random_source_before_cards() {
        let (mut a, mut b) = pair();
        let mut rng = snapshot();
        let mut raw = vec![];
        let mut draws = 0;
        let mut ctx = Context {
            force_injury: true,
            ball_team_turn: 1,
            ..Default::default()
        };
        ctx.teams[1].profile = true;
        let r = resolve(
            &mut ctx,
            &mut a,
            &mut b,
            "action_capture",
            true,
            None,
            &mut rng,
            &mut raw,
            &mut || {
                draws += 1;
                Ok(0.5)
            },
        )
        .unwrap();
        assert!(r.injured);
        assert_eq!(draws, 1);
        assert_eq!(r.recovery_days, Some(9.));
        assert_eq!(
            b.energy, 100.,
            "native insert_trauma changes campaign energy, not field energy"
        );
        assert_eq!(r.injury_energy, Some(60.));
        assert_eq!(r.injury_duration, Some(9.));
        assert_eq!(
            r.checks.iter().map(|x| x.kind.as_str()).collect::<Vec<_>>(),
            ["Injury", "Red card", "Yellow card"]
        );
        assert_eq!(raw.len(), 3);
        assert_eq!(rng.generator.index, 8);
        assert_eq!(ctx.teams[1].injured_count, 1);
        assert_eq!(ctx.teams[1].injury_recovery_count, 1);
    }
    #[test]
    fn ai_injury_retains_base_duration_separately_from_campaign_remaining_days() {
        for instant in [false, true] {
            let (mut a, mut b) = pair();
            b.energy = 73.;
            let mut rng = snapshot();
            let mut ctx = Context {
                force_injury: true,
                ball_team_turn: 1,
                ..Default::default()
            };
            ctx.teams[1].remaining_days = 7.25;
            ctx.teams[1].instant_energy = instant;
            let mut raw = vec![];
            let mut draws = 0;
            let result = resolve(
                &mut ctx,
                &mut a,
                &mut b,
                "action_capture",
                true,
                None,
                &mut rng,
                &mut raw,
                &mut || {
                    draws += 1;
                    Ok(0.5)
                },
            )
            .unwrap();
            assert_eq!(result.injury_duration, Some(9.));
            assert_eq!(result.recovery_days, Some(16.25));
            assert_eq!(result.injury_energy, if instant { None } else { Some(60.) });
            assert_eq!(b.energy, 73.);
            assert_eq!(draws, 1);
            assert_eq!(ctx.teams[1].injury_recovery_count, 1);
        }
    }
    #[test]
    fn red_and_second_yellow_stoppage_and_perks() {
        let (mut a, mut b) = pair();
        a.card = 1;
        a.stamina_card = true;
        b.position = [1, 3];
        a.position = [2, 3];
        let mut ctx = Context {
            force_card: 1,
            injuries_enabled: false,
            ..Default::default()
        };
        let mut rng = snapshot();
        let mut raw = vec![];
        let r = resolve(
            &mut ctx,
            &mut a,
            &mut b,
            "action_capture",
            true,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!(),
        )
        .unwrap();
        assert!(r.second_yellow);
        assert_eq!(r.card, 2);
        assert_eq!(r.suspension, 2.);
        assert_eq!(r.restart, "Penalty");
        assert_eq!(ctx.teams[0].red_cards, 1);
        ctx.force_card = 2;
        ctx.teams[0].red_cards = 3;
        let r = resolve(
            &mut ctx,
            &mut a,
            &mut b,
            "action_capture",
            true,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!(),
        )
        .unwrap();
        assert_eq!(r.checks.len(), 1);
        assert_eq!(r.suspension, 1.);
        assert_eq!(r.restart, "Technical stoppage");
    }
    #[test]
    fn debug_injury_does_not_force_a_general_foul() {
        let (mut a, mut b) = pair();
        a.position = [4, 3];
        b.position = [5, 3];
        let mut ctx = Context {
            duration: 20.,
            force_injury: true,
            ball_team_turn: 1,
            ..Default::default()
        };
        let mut rng = snapshot();
        let mut raw = vec![];
        let r = resolve(
            &mut ctx,
            &mut a,
            &mut b,
            "action_capture",
            false,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!(),
        )
        .unwrap();
        assert!(!r.foul);
        assert_eq!(r.checks.len(), 1);
        assert_eq!(raw.len(), 1);
    }
    #[test]
    fn objective_protection_still_consumes_injury_check() {
        let (mut a, mut b) = pair();
        b.cannon_shot = true;
        let mut ctx = Context {
            objective: Some("goal_2".into()),
            ball_team_turn: 1,
            ..Default::default()
        };
        ctx.teams[1].profile = true;
        let mut rng = snapshot();
        let mut raw = vec![];
        let r = resolve(
            &mut ctx,
            &mut a,
            &mut b,
            "action_capture",
            true,
            None,
            &mut rng,
            &mut raw,
            &mut || panic!(),
        )
        .unwrap();
        assert!(!r.injured);
        assert_eq!(r.checks[0].kind, "Injury");
        assert_eq!(r.checks[0].chance, 0.);
        assert_eq!(raw.len(), 3);
    }
    #[test]
    fn captured_turn_state_rejects_invalid_native_clock_and_point_limits() {
        let valid = TurnState {
            duration_base: 45.,
            max_duration: 45.,
            duration_extra: 0.5,
            duration_extra_locked: false,
            period: 2,
            actions_per_turn: 3,
            ball_age: 0,
            skip: [false, true],
            extra_points: [1, 0],
            restart_active: false,
            terminated: false,
        };
        assert!(valid.validate().is_ok());
        let mut bad = valid.clone();
        bad.max_duration = f32::NAN;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.duration_extra = -1.;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.actions_per_turn = 0;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.period = 3;
        assert!(bad.validate().is_err());
        let mut bad = valid.clone();
        bad.extra_points[1] = 1000001;
        assert!(bad.validate().is_err());
        assert_eq!(
            serde_json::from_str::<TurnState>(&serde_json::to_string(&valid).unwrap())
                .unwrap()
                .skip,
            [false, true]
        );
    }
}
