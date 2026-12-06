//! Open-play calculator. Enumerates integer rolls, preserving the shared attacking roll.
use crate::format::Result;
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct SkillModifiers {
    pub base: f64,
    pub before_weather: f64,
    pub after_weather: f64,
    /// Initial-only active effects, excluding the separately recomputed snow penalty.
    #[serde(default)]
    pub initial_only: f64,
    /// Captured update_man weather addition; passive skill energy does not
    /// recompute it. None lets independent scenarios calculate a fresh value.
    #[serde(default)]
    pub snow_penalty: Option<f64>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Footballer {
    pub id: u32,
    pub name: String,
    pub team: u8,
    pub x: i32,
    pub y: i32,
    pub class: String,
    pub attributes: [f64; 4],
    pub giftedness: u8,
    #[serde(default)]
    pub skill_modifiers: Option<SkillModifiers>,
    #[serde(default)]
    pub head_class_bonus_included: bool,
    #[serde(default = "full_energy")]
    pub energy: f64,
    #[serde(default = "full_energy")]
    pub max_energy: f64,
    #[serde(default)]
    pub abilities: std::collections::BTreeMap<String, u8>,
    #[serde(default = "yes")]
    pub class_active: bool,
    /// Native role can differ from learned class (e.g. an outfield player in goal).
    #[serde(default)]
    pub goalkeeper: Option<bool>,
    /// Effects applied after fatigue/weather, needed when zero energy prevents
    /// recovering the pre-fatigue value by division.
    #[serde(default)]
    pub post_condition_attributes: [f64; 4],
    #[serde(default)]
    pub wall: bool,
}
impl Footballer {
    pub(crate) fn is_goalkeeper(&self) -> bool {
        self.goalkeeper
            .unwrap_or(matches!(self.class.as_str(), "G" | "GK"))
    }
}
/// Scene.ball must name a player for the manual calculator's schema, even
/// when the native match has no owner. Pick an available acting player only;
/// the captured ball slots and ball_position remain the possession authority.
/// Interval advice needs a Scene actor, but no side has an active playing turn.
/// This is a schema placeholder only; roster ownership and ball position stay intact.
pub(crate) fn halftime_actor(players:&[Footballer],context:&crate::discipline::Captured)->Result<u32>{
    if !crate::halftime_advice::is_halftime(context){return Err("No halftime interval is available".into());}
    players.iter().filter(|p|context.game.teams[p.team as usize].profile)
        .min_by_key(|p|context.players.get(&p.id).is_some_and(|n|n.injured||n.card==2))
        .or_else(||players.first()).map(|p|p.id).ok_or_else(||"Missing halftime field squad".into())
}
pub fn loose_ball_actor(players: &[Footballer], context: &crate::discipline::Captured) -> Result<u32> {
    if context.restarts.iter().any(|r| r.ball_slot != -1 || r.phase.is_some()
        || r.free_kick || r.corner || r.throw_in) {
        return Err("The restart has no identifiable taker; finish its setup in the game".into());
    }
    if !playable_point(context.ball_position) {
        return Err("The ball is outside the playable field; wait for the restart".into());
    }
    let active: Vec<_> = context.restarts.iter().enumerate().filter(|(_,r)|r.turns_remaining>0.).collect();
    if active.len()!=1 {
        return Err("No single active planning turn is available for the loose ball".into());
    }
    let side=active[0].0 as u8;
    players.iter().filter(|p| p.team==side && !p.wall
        && context.players.get(&p.id).is_some_and(|n| !n.unavailable && !n.injured && n.card!=2))
        .min_by_key(|p|(p.x-context.ball_position[0]).abs().max((p.y-context.ball_position[1]).abs()))
        .map(|p|p.id).ok_or_else(||"No available player can be selected for the loose-ball turn".into())
}
/// A restart setup can precede taker selection and ordinary action points.
/// Select only an input-schema placeholder; the phase and ball slots retain
/// the actual restart/possession state, without inventing a taker.
pub(crate) fn restart_setup_actor(players: &[Footballer], context: &crate::discipline::Captured) -> Result<u32> {
    let phases: Vec<_> = context.restarts.iter().filter_map(|r| r.phase.as_ref()).collect();
    if phases.len() != 1 || context.restarts.iter().any(|r| r.ball_slot != -1) {
        return Err("Restart setup requires one phase and no captured owner".into());
    }
    let phase = phases[0];
    phase.validate()?;
    if phase.kind == "penalty" { return Err("Penalty setup requires its captured participants".into()); }
    players.iter().filter(|p| p.team == phase.active_team && !p.wall
        && context.players.get(&p.id).is_some_and(|n| !n.injured && n.card != 2))
        .min_by_key(|p| (p.x-phase.ball[0]).abs().max((p.y-phase.ball[1]).abs()))
        .map(|p|p.id).ok_or_else(|| "No field player is available for restart setup".into())
}
#[cfg(test)]
mod loose_live_tests {
    use super::*;
    fn fixture() -> (Scene,crate::discipline::Captured) {
        let (mut s,mut c,_)=crate::turn_patches::tests::fixture();
        for r in &mut c.restarts {r.ball_slot=-1;r.turns_remaining=0.;r.phase=None;r.free_kick=false;r.corner=false;r.throw_in=false;}
        c.restarts[1].turns_remaining=3.;c.game.ball_team_turn=-1;c.ball_position=[5,4];
        for p in &mut s.players {p.x=if p.team==1 {5}else{4};p.y=3;}
        for n in c.players.values_mut() {n.unavailable=false;n.injured=false;n.card=0;}
        (s,c)
    }
    #[test]
    fn selects_available_active_team_actor_without_creating_possession() {
        let (s,c)=fixture();
        let before=serde_json::to_value(&c).unwrap();
        assert_eq!(loose_ball_actor(&s.players,&c).unwrap(),101);
        assert_eq!(serde_json::to_value(&c).unwrap(),before);
        assert!(c.restarts.iter().all(|r|r.ball_slot==-1));
        let mut c=c.clone();c.players.get_mut(&101).unwrap().unavailable=true;
        assert!(loose_ball_actor(&s.players,&c).is_err());
    }
    #[test]
    fn does_not_guess_possession_restart_takers_or_an_inactive_turn() {
        let (s,mut c)=fixture();
        c.restarts[1].turns_remaining=0.;assert!(loose_ball_actor(&s.players,&c).is_err());
        c.restarts[1].turns_remaining=3.;c.restarts[1].ball_slot=0;
        assert!(loose_ball_actor(&s.players,&c).is_err());
        c.restarts[1].ball_slot=-1;c.restarts[1].free_kick=true;
        assert!(loose_ball_actor(&s.players,&c).is_err());
        c.restarts[1].free_kick=false;c.ball_position=[-1,3];
        assert!(loose_ball_actor(&s.players,&c).is_err());
    }
    #[test]
    fn restart_setup_uses_phase_side_without_creating_a_taker_or_possession() {
        let (s, mut c) = fixture();
        c.restarts[1].turns_remaining = 0.;
        c.restarts[0].phase = Some(crate::arrangements::Phase {
            kind: "free_kick".into(), kick_team: 0, active_team: 1, move_count: 0,
            throw_range: None, ball: [8,2], wall_position: Some([9,2]), penalty: None, victim_link_id: None,
        });
        let original = serde_json::to_value(&c).unwrap();
        assert_eq!(restart_setup_actor(&s.players, &c).unwrap(), 101);
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
        c.restarts[1].phase = c.restarts[0].phase.clone();
        assert!(restart_setup_actor(&s.players, &c).is_err());
    }
}
/// Conditioned values in display units, retaining native single-precision bits.
pub fn effective_attributes(p: &Footballer, weather: &str) -> [f64; 4] {
    std::array::from_fn(|i| {
        crate::native_math::effective_attribute(
            p.attributes[i],
            p.post_condition_attributes[i],
            p.energy,
            weather,
            i,
        )
    })
}
fn yes() -> bool {
    true
}
fn full_energy() -> f64 {
    100.
}
fn normal_weather() -> String {
    "normal".into()
}
/// Native weak_param threshold is absolute energy, rather than percentage of maximum.
pub fn energy_factor(energy: f64) -> f64 {
    (energy / 50.).clamp(0., 1.)
}
pub fn weather_factor(weather: &str, attribute: usize) -> f64 {
    if weather == "rain" && attribute == 1 {
        0.6
    } else {
        1.
    }
}
fn default_genius_factor() -> f64 {
    3.
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Scene {
    pub players: Vec<Footballer>,
    pub actor: u32,
    pub ball: u32,
    pub target: [i32; 2],
    pub action: String,
    #[serde(default)]
    pub rng: String,
    #[serde(default = "normal_weather")]
    pub weather: String,
    #[serde(default = "default_genius_factor")]
    pub genius_factor: f64,
    #[serde(default)]
    pub receiver: Option<u32>,
}
#[derive(Clone, Serialize, Debug)]
pub struct Outcome {
    pub label: String,
    pub probability: f64,
    pub player: Option<u32>,
}
#[derive(Clone, Serialize, Debug)]
pub struct Contest {
    pub label: String,
    pub players: Vec<u32>,
    pub attack: f64,
    pub defence: f64,
    pub attack_potential: u32,
    pub defence_potential: u32,
    pub attack_min: u32,
    pub defence_min: u32,
    pub tile: [i32; 2],
    pub kind: String,
}
#[derive(Clone, Serialize, Debug)]
pub struct Analysis {
    pub legal: bool,
    pub reason: String,
    pub outcomes: Vec<Outcome>,
    pub contests: Vec<Contest>,
    pub route: Vec<[i32; 2]>,
    pub success: f64,
    pub notes: Vec<String>,
    pub effective_attributes: std::collections::BTreeMap<u32, [f64; 4]>,
}
const ACTIONS: [&str; 27] = [
    "clearance",
    "header_clearance",
    "hard_tackle",
    "am_feint",
    "end_turn",
    "swap",
    "hold",
    "pressing",
    "precision",
    "power",
    "pass",
    "tackle",
    "dribble",
    "move",
    "lofted",
    "cross",
    "flankrun",
    "kickaway",
    "breakin",
    "olympic",
    "throwin",
    "rollup",
    "feint",
    "nutmeg",
    "cannon",
    "longpass",
    "layoff",
];
fn distance(a: [i32; 2], b: [i32; 2]) -> i32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
}
pub(crate) fn point(p: &Footballer) -> [i32; 2] {
    [p.x, p.y]
}
/// init_map_param fills team0 then team1 in field-slot order; later writes win.
/// Distinct from search_map, which returns the first team0/team1 match.
pub(crate) fn action_map_occupant(s:&Scene,tile:[i32;2])->Option<usize> {
    s.players.iter().enumerate().filter(|(_,p)|!p.wall && point(p)==tile)
        .max_by_key(|(_,p)|(p.team,p.id)).map(|(i,_)|i)
}
pub(crate) fn search_map_occupant(s:&Scene,tile:[i32;2])->Option<usize> {
    s.players.iter().enumerate().filter(|(_,p)|!p.wall && point(p)==tile)
        .min_by_key(|(_,p)|(p.team,p.id)).map(|(i,_)|i)
}
/// Installed action.check_point: the two goal columns contain only row 3.
pub(crate) fn playable_point([x, y]: [i32; 2]) -> bool {
    (0..=6).contains(&y) && ((1..=10).contains(&x) || [0, 11].contains(&x) && y == 3)
}
fn inside(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
pub fn route(a: [i32; 2], b: [i32; 2]) -> Vec<[i32; 2]> {
    let mut out = vec![];
    let (mut x, mut y) = (a[0], a[1]);
    let (dx, dy) = ((b[0] - x).abs(), -(b[1] - y).abs());
    let (sx, sy) = ((b[0] - x).signum(), (b[1] - y).signum());
    let mut e = dx + dy;
    while [x, y] != b {
        let twice = 2 * e;
        if twice >= dy {
            e += dy;
            x += sx;
        }
        if twice <= dx {
            e += dx;
            y += sy;
        }
        out.push([x, y]);
    }
    out
}
fn minimum(max: u32, rng: &str, gift: u8) -> u32 {
    let fraction = match rng {
        "reduced" => 0.3,
        "reduced_plus" => [0., 0.1, 0.2, 0.3, 0.4, 0.6][gift as usize],
        _ => 0.,
    };
    (crate::native_math::round(max as f32 * fraction as f32) as u32)
        .max(1)
        .min(max)
}
pub(crate) fn max_roll(n: f64) -> u32 {
    crate::native_math::round(n as f32).max(1.) as u32
}
pub(crate) fn roll_range(potential: u32, rng: &str, gift: u8) -> (u32, u32) {
    let low = minimum(potential, rng, gift);
    (if potential > low { potential - 1 } else { low }, low)
}
/// P(defending roll <= a). The installed check_param uses >= for the initiating player.
pub(crate) fn beat(a: u32, d: u32, low: u32) -> f64 {
    if a < low {
        0.
    } else {
        (a.min(d) - low + 1) as f64 / (d - low + 1) as f64
    }
}
pub(crate) fn invalid(reason: impl Into<String>) -> Analysis {
    Analysis {
        legal: false,
        reason: reason.into(),
        outcomes: vec![],
        contests: vec![],
        route: vec![],
        success: 0.,
        notes: vec![],
        effective_attributes: Default::default(),
    }
}
pub fn calculate(s: &Scene) -> Result<Analysis> { calculate_impl(s, false) }
/// Same legality gates without enumerating independent-roll probabilities.
/// Seeded search computes its actual outcome in the shared native replay.
pub(crate) fn legal(s: &Scene) -> Result<bool> { Ok(calculate_impl(s, true)?.legal) }
fn calculate_impl(s: &Scene, legality_only: bool) -> Result<Analysis> {
    if !["normal", "rain", "snow", "hot"].contains(&s.weather.as_str()) {
        return Err("Unknown weather condition".into());
    }
    if !s.genius_factor.is_finite() || !(1. ..=5.).contains(&s.genius_factor) {
        return Err("Giftedness factor must be between 1 and 5".into());
    }
    if s.players.len() > 22 {
        return Err("A pitch can contain at most 11 players per team".into());
    }
    if !ACTIONS.contains(&s.action.as_str()) {
        return Err("Unknown play".into());
    }
    if !["normal", "reduced", "reduced_plus", ""].contains(&s.rng.as_str()) {
        return Err("Unknown RNG mode".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut cells = std::collections::BTreeMap::new();
    let mut counts = [0; 2];
    for p in &s.players {
        if p.skill_modifiers.as_ref().is_some_and(|m| {
            !m.base.is_finite()
                || !(1. ..=1000.).contains(&m.base)
                || [m.before_weather, m.after_weather, m.initial_only]
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 1000.)
                || m.snow_penalty
                    .is_some_and(|v| !v.is_finite() || !(0. ..=1000.).contains(&v))
        }) || p.team > 1
            || p.abilities.len() > 48
            || p.abilities.iter().any(|(k, v)| k.len() > 80 || *v > 10)
            || !p.energy.is_finite()
            || !p.max_energy.is_finite()
            || !(1. ..=1000.).contains(&p.max_energy)
            || !(0. ..=p.max_energy).contains(&p.energy)
            || p.giftedness > 5
            || p.post_condition_attributes
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 1000.)
            || !(inside(point(p))
                || (matches!(s.action.as_str(), "throwin" | "clearance")
                    && p.id == s.actor
                    && (0..12).contains(&p.x)
                    && [-1, 7].contains(&p.y)))
            || p.attributes
                .iter()
                .any(|v| !v.is_finite() || *v <= 0. || *v > 1000.)
            || p.name.len() > 160
            || ![
                "?", "G", "D", "M", "F", "GK", "DF", "MF", "FW", "SW", "LD", "CD", "RD", "DM",
                "LM", "CM", "RM", "AM", "LF", "CF", "RF",
            ]
            .contains(&p.class.as_str())
        {
            return Err("Invalid player, class, attribute or field position".into());
        }
        let previous=cells.entry(point(p)).or_insert([None;2]);
        let compatible=previous[p.team as usize].is_none_or(|wall|p.wall && wall)
            && previous[1-p.team as usize].is_none_or(|wall|cfg!(feature="native-opposing-occupancy") && !p.wall && !wall);
        if !ids.insert(p.id) || !compatible {
            return Err("Each player needs a unique ID and an unoccupied tile".into());
        }
        previous[p.team as usize]=Some(p.wall);
        counts[p.team as usize] += 1;
    }
    if counts.iter().any(|n| *n > 11) {
        return Err("Each team can have at most 11 players".into());
    }
    // Inputs exclude only energy/weather, retaining the other match bonuses.
    // Apply the conditions once to every participant, including interceptors and keepers.
    let mut conditioned = s.clone();
    for p in &mut conditioned.players {
        p.attributes = std::array::from_fn(|i| {
            crate::native_math::effective_attribute(
                p.attributes[i],
                p.post_condition_attributes[i],
                p.energy,
                &s.weather,
                i,
            )
        });
    }
    let s = &conditioned;
    let a = s
        .players
        .iter()
        .find(|p| p.id == s.actor)
        .ok_or("Choose a player to perform the play")?;
    let owner = s
        .players
        .iter()
        .find(|p| p.id == s.ball)
        .ok_or("Choose the player with the ball")?;
    let goal = [if a.team == 0 { 11 } else { 0 }, 3];
    let shot = ["precision", "power"].contains(&s.action.as_str());
    let target = s.target;
    if !inside(target) {
        return Ok(invalid("Choose a target tile inside the pitch"));
    }
    if shot && target != goal {
        return Ok(invalid("Choose the opposing goal as the shot target"));
    }
    let at = point(a);
    let d = distance(at, target);
    let receiver = if cfg!(feature="native-opposing-occupancy") {
        if matches!(s.action.as_str(),"pass"|"lofted") {
            // Native allocation visits the friendly list even when execution's
            // map param at the same square belongs to the other side.
            s.players.iter().find(|p|!p.wall && point(p)==target && p.team==a.team)
        }else{action_map_occupant(s,target).map(|i|&s.players[i])}
    }else{s.players.iter().find(|p|point(p)==target)};
    if matches!(
        s.action.as_str(),
        "move"
            | "hold"
            | "pressing"
            | "end_turn"
            | "swap"
            | "hard_tackle"
            | "am_feint"
            | "header_clearance"
            | "clearance"
    ) {
        return Ok(crate::movement::calculate(s, a));
    }
    if matches!(s.action.as_str(), "tackle" | "rollup") {
        if s.action == "tackle" && target != point(owner) {
            return Ok(invalid(
                "Choose the opposing ball carrier as the tackle target",
            ));
        }
        if owner.team == a.team {
            return Ok(invalid("Tackle an opponent with the ball"));
        }
        if distance(at, point(owner)) != 1 {
            return Ok(invalid("A tackle needs the opponent on an adjacent tile"));
        }
    } else if a.id != owner.id {
        return Ok(invalid(
            "The selected player must have the ball for this play",
        ));
    }
    if s.action == "cross" {
        return Ok(crate::crossing::calculate(s, a));
    }
    if matches!(
        s.action.as_str(),
        "flankrun"
            | "kickaway"
            | "breakin"
            | "olympic"
            | "throwin"
            | "rollup"
            | "feint"
            | "nutmeg"
            | "cannon"
            | "longpass"
            | "layoff"
    ) {
        return Ok(crate::movement::calculate(s, a));
    }
    if shot && !(1..=4).contains(&d) {
        return Ok(invalid(
            "Normal shots require the opposing goal within four tiles",
        ));
    }
    if s.action == "pass" {
        if !(1..=3).contains(&d) {
            return Ok(invalid(
                "Ground passes require a teammate one to three tiles away",
            ));
        }
        if !receiver.is_some_and(|p| p.team == a.team && p.id != a.id) {
            return Ok(invalid("Choose a teammate as the pass target"));
        }
    }
    if s.action == "lofted" && !(2..=5).contains(&d) {
        return Ok(invalid(
            "Lofted passes require a target two to five tiles away",
        ));
    }
    if s.action == "lofted" && !receiver.is_some_and(|p| p.team == a.team && p.id != a.id) {
        return Ok(invalid("Lofted passes require a teammate as the target"));
    }
    if s.action == "lofted"
        && receiver.is_some_and(|p| {
            let own = if p.team == 0 { 0 } else { 11 };
            let inner = if p.team == 0 { 1 } else { 10 };
            p.is_goalkeeper() && (point(p) == [own, 3] || p.x == inner && (2..=4).contains(&p.y))
        })
    {
        return Ok(invalid(
            "Choose a teammate outside the goalkeeper's protected area",
        ));
    }
    if s.action == "dribble" {
        let validation = crate::movement::calculate(s, a);
        if !validation.legal {
            return Ok(validation);
        }
        if d != 1 {
            return Ok(validation);
        }
        if receiver.is_some_and(|p| p.team == a.team) {
            return Ok(invalid("A dribble cannot target a teammate"));
        }
    }
    if legality_only {
        let mut result = invalid("Legal play");
        result.legal = true;
        return Ok(result);
    }
    let target = if s.action == "tackle" {
        point(owner)
    } else {
        target
    };
    let path = route(at, target);
    let mut result=Analysis{legal:true,reason:"Legal open-play setup".into(),outcomes:vec![],contests:vec![],route:path.clone(),success:0.,effective_attributes:s.players.iter().map(|p|(p.id,p.attributes)).collect(),notes:vec!["Attribute inputs exclude energy and weather penalties. Below 50 energy, all four attributes are multiplied by energy / 50; at 50 or higher there is no fatigue penalty. Other match/class bonuses remain part of the inputs.".into(),"Rain multiplies Passing by 0.6. Heat adds 3 to native action energy costs, rather than changing the current attribute duel; snow affects skill potential. Skill actions, action sequences, and foul/card outcomes are outside these open-play models.".into(),"Percentages enumerate equally likely integer rolls. In this installed build, sequence(max−min) excludes the upper endpoint: normal potential 10 draws 1–9; potential 1 is fixed at 1. A shared attacking roll is retained across the interception chain; ties favour the initiating player. Balanced-roll history is used only in the separate live Draw forecast, not in these independent-roll percentages.".into()]};
    if s.action == "lofted" {
        // The landing factor rolls once against Passing (check_lofted_param).
        let threshold = [25., 35., 60., 110.][(d - 2) as usize];
        let potential = max_roll(a.attributes[1]);
        let (max, min) = roll_range(potential, &s.rng, a.giftedness);
        let (factor_max, factor_min) = roll_range(threshold as u32, &s.rng, 0);
        let hit = (min..=max)
            .map(|r| beat(r, factor_max, factor_min))
            .sum::<f64>()
            / (max - min + 1) as f64;
        result.outcomes = vec![
            Outcome {
                label: "Accurate landing on target".into(),
                probability: hit,
                player: receiver.map(|p| p.id),
            },
            Outcome {
                label: "Inaccurate landing / scatter".into(),
                probability: 1. - hit,
                player: None,
            },
        ];
        result.success = hit;
        result.contests.push(Contest {
            label: "Passing versus landing difficulty".into(),
            players: vec![],
            attack: max as f64,
            defence: factor_max as f64,
            attack_potential: potential,
            defence_potential: threshold as u32,
            attack_min: min,
            defence_min: factor_min,
            tile: target,
            kind: "landing".into(),
        });
        result.notes.push("Landing accuracy only: aerial interceptions, subsequent receiving duels and headers are separate plays and are not included in these two outcomes.".into());
        return Ok(result);
    }
    let mut attack = match s.action.as_str() {
        "pass" => a.attributes[1],
        "tackle" => a.attributes[2],
        "dribble" => a.attributes[3],
        _ => a.attributes[0],
    };
    if shot {
        let mut factor = [1f32, 0.8, 0.5, 0.3][(d - 1) as usize];
        if a.class == "AM" && a.class_active {
            factor = 1. - (1. - factor) * 0.5;
        }
        attack = crate::native_math::attribute_roll(attack, factor as f64) as f64;
        result.notes.push(format!(
            "Shot distance: {d} tiles; Accuracy multiplier: {:.0}%.",
            factor * 100.
        ));
    }
    let mut blocks: Vec<(Vec<&Footballer>, f64, String, [i32; 2])> = vec![];
    if s.action == "tackle" {
        blocks.push((
            vec![owner],
            owner.attributes[3],
            format!("{} retains possession", owner.name),
            point(owner),
        ));
    } else {
        let mut used = std::collections::BTreeSet::new();
        for tile in &path {
            let direct = s
                .players
                .iter()
                .find(|p| p.team != a.team && point(p) == *tile);
            let mut group = vec![];
            if let Some(p) = direct {
                group.push(p);
            }
            for p in &s.players {
                if p.team == a.team || used.contains(&p.id) || group.iter().any(|q| q.id == p.id) {
                    continue;
                }
                let radius = match (p.class.as_str(), s.action.as_str()) {
                    ("DF", "pass") => 1,
                    ("DM", "pass") => 2,
                    ("DF" | "D" | "SW", "precision" | "power") => 1,
                    _ => 0,
                };
                if p.class_active && radius > 0 && distance(point(p), *tile) <= radius {
                    group.push(p);
                }
                if s.action == "dribble" && distance(point(p), *tile) == 1 {
                    group.push(p);
                }
            }
            group.retain(|p| !used.contains(&p.id));
            if group.is_empty() {
                continue;
            }
            // A stationary goalkeeper contests shots only from the goal tile or the route.
            let mut total = 0f32;
            for p in &group {
                used.insert(p.id);
                let direct = point(p) == *tile;
                let keeper = p.class == "GK" || p.class == "G";
                let factor: f32 = if shot {
                    if s.action == "precision" {
                        if keeper || direct {
                            0.65
                        } else {
                            0.55
                        }
                    } else if keeper || direct {
                        1.
                    } else {
                        0.8
                    }
                } else if s.action == "pass" {
                    if direct {
                        1.
                    } else if p.class == "DM" {
                        1.
                    } else {
                        0.5
                    }
                } else {
                    1.
                };
                let factor = if s.action == "pass" && p.class == "DM" && direct {
                    factor * 2.
                } else {
                    factor
                };
                let factor = if s.action == "pass" && a.class == "AM" && a.class_active {
                    factor * 0.4
                } else {
                    factor
                };
                total += (p.attributes[2] / 100.) as f32 * factor;
            }
            let names = group
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(" + ");
            let label = if s.action == "power" {
                format!("Rebound at {names}")
            } else if s.action == "dribble" {
                format!("Dispossessed by {names}")
            } else if shot && group.iter().any(|p| p.class == "GK" || p.class == "G") {
                format!("Saved by {names}")
            } else {
                format!("Intercepted by {names}")
            };
            blocks.push((group, total as f64 * 100., label, *tile));
        }
    }
    let potential = max_roll(attack);
    let (max, min) = roll_range(potential, &s.rng, a.giftedness);
    let ranges = blocks
        .iter()
        .map(|(ps, v, _, _)| roll_range(max_roll(*v), &s.rng, ps[0].giftedness))
        .collect::<Vec<_>>();
    let mut fails = vec![0.; blocks.len()];
    let mut success = 0.;
    for roll in min..=max {
        let mut reach = 1. / (max - min + 1) as f64;
        for (i, (dm, lo)) in ranges.iter().enumerate() {
            let win = beat(roll, *dm, *lo);
            fails[i] += reach * (1. - win);
            reach *= win;
        }
        success += reach;
    }
    result.success = success;
    result.outcomes.push(Outcome {
        label: match s.action.as_str() {
            "precision" | "power" => "Goal",
            "pass" => "Pass completed",
            "tackle" => "Ball won",
            "dribble" => "Dribble completed",
            _ => "Success",
        }
        .into(),
        probability: success,
        player: Some(a.id),
    });
    for (i, (ps, def, label, tile)) in blocks.iter().enumerate() {
        result.contests.push(Contest {
            label: label.clone(),
            players: ps.iter().map(|p| p.id).collect(),
            attack: max as f64,
            defence: ranges[i].0 as f64,
            attack_potential: potential,
            defence_potential: max_roll(*def),
            attack_min: min,
            defence_min: ranges[i].1,
            tile: *tile,
            kind: if s.action == "tackle" || s.action == "dribble" {
                "duel"
            } else if ps.iter().any(|p| p.class == "G" || p.class == "GK") {
                "save"
            } else {
                "interception"
            }
            .into(),
        });
        result.outcomes.push(Outcome {
            label: label.clone(),
            probability: fails[i],
            player: ps.first().map(|p| p.id),
        });
    }
    if s.action == "tackle" {
        result.notes.push("Clean attribute duel: foul, injury and card probabilities depend on facing, referee and match history and are not included.".into());
    }
    if s.action == "power" {
        result.notes.push("Power-shot failures generate a rebound. This view identifies the blocker, not the subsequent random rebound destination or possession.".into());
    }
    result.notes.push("Open-play route model: nearby class interceptors sharing a route tile are grouped. Dead-ball walls, offsides, prior-action patches and automatic repositioning are outside this setup.".into());
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_map_and_ui_selection_keep_distinct_opposing_occupancy_orders() {
        let mut s=Scene{players:vec![p(102,1,4,3,"DF",[1.,1.,40.,1.]),p(2,0,4,3,"MF",[1.,20.,1.,1.]),p(1,0,2,3,"MF",[1.,20.,1.,1.])],
            actor:1,ball:1,target:[4,3],action:"pass".into(),rng:"normal".into(),weather:"normal".into(),genius_factor:3.,receiver:None};
        assert_eq!(s.players[action_map_occupant(&s,[4,3]).unwrap()].id,102);
        assert_eq!(s.players[search_map_occupant(&s,[4,3]).unwrap()].id,2);
        s.players.reverse();
        assert_eq!(s.players[action_map_occupant(&s,[4,3]).unwrap()].id,102);
        assert_eq!(s.players[search_map_occupant(&s,[4,3]).unwrap()].id,2);
        if cfg!(feature="native-opposing-occupancy") {assert!(calculate(&s).unwrap().legal);}else{assert!(calculate(&s).is_err());}
        let duplicate=p(3,0,4,3,"DF",[1.,1.,40.,1.]);s.players.push(duplicate);
        assert!(calculate(&s).is_err(),"Same-team overlap remains unsupported");
    }
    #[test]
    fn post_condition_boosts_survive_zero_energy_without_weather_reapplication() {
        let mut s = Scene {
            players: vec![
                p(1, 0, 4, 3, "M", [1., 10., 1., 10.]),
                p(2, 0, 6, 3, "M", [1., 10., 1., 10.]),
            ],
            actor: 1,
            ball: 1,
            target: [6, 3],
            action: "pass".into(),
            rng: "normal".into(),
            weather: "rain".into(),
            genius_factor: 3.,
            receiver: None,
        };
        s.players[0].energy = 0.;
        s.players[0].post_condition_attributes = [0., 10., 0., 5.];
        let result = calculate(&s).unwrap();
        assert!(result.legal);
        assert!(result.effective_attributes[&1]
            .iter()
            .zip([0., 10., 0., 5.])
            .all(|(a, b)| (a - b).abs() < 0.00001));
        s.players[0].energy = 25.;
        assert!((calculate(&s).unwrap().effective_attributes[&1][1] - 13.).abs() < 0.00001);
        s.players[0].post_condition_attributes[1] = f64::NAN;
        assert!(calculate(&s).is_err());
    }
    fn p(id: u32, team: u8, x: i32, y: i32, class: &str, attrs: [f64; 4]) -> Footballer {
        Footballer {
            id,
            name: format!("Player {id}"),
            team,
            x,
            y,
            class: class.into(),
            attributes: attrs,
            giftedness: 0,
            skill_modifiers: None,
            head_class_bonus_included: false,
            energy: 100.,
            max_energy: 100.,
            abilities: Default::default(),
            class_active: true,
            goalkeeper: None,
            post_condition_attributes: [0.; 4],
            wall: false,
        }
    }
    fn scene() -> Scene {
        Scene {
            players: vec![
                p(1, 0, 9, 3, "CF", [100.; 4]),
                p(2, 1, 11, 3, "GK", [100.; 4]),
            ],
            actor: 1,
            ball: 1,
            target: [11, 3],
            action: "precision".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        }
    }
    #[test]
    fn exact_ties_and_integer_rolls() {
        assert_eq!(beat(1, 1, 1), 1.);
        let mut s = scene();
        s.action = "tackle".into();
        s.actor = 2;
        s.players[0].x = 10;
        s.target = [10, 3];
        let a = calculate(&s).unwrap();
        assert!((a.success - 50. / 99.).abs() < 1e-10);
    }
    #[test]
    fn legal_and_probability_mass() {
        for act in ["precision", "power"] {
            for rng in ["normal", "reduced", "reduced_plus"] {
                let mut s = scene();
                s.action = act.into();
                s.rng = rng.into();
                let a = calculate(&s).unwrap();
                assert!(a.legal);
                assert!((a.outcomes.iter().map(|x| x.probability).sum::<f64>() - 1.).abs() < 1e-10);
            }
        }
        let mut s = scene();
        s.players[0].x = 5;
        assert!(!calculate(&s).unwrap().legal);
    }
    #[test]
    fn shared_attack_roll() {
        let mut s = scene();
        s.players.push(p(3, 1, 10, 3, "CD", [100.; 4]));
        let a = calculate(&s).unwrap();
        let brute = (1..=79)
            .map(|r| {
                let w = beat(r, 64, 1);
                w * w
            })
            .sum::<f64>()
            / 79.;
        assert!((a.success - brute).abs() < 1e-10);
    }
    #[test]
    fn rejects_invalid_fields() {
        let mut s = scene();
        s.players[0].attributes[0] = f64::NAN;
        assert!(calculate(&s).is_err());
    }
    #[test]
    fn dribble_duel_does_not_require_a_class_ability() {
        let mut s = scene();
        s.action = "dribble".into();
        s.target = [10, 3];
        s.players[1].class_active = false;
        let r = calculate(&s).unwrap();
        assert!(r.legal);
        assert_eq!(r.contests.len(), 1);
        assert!((r.success - 50. / 99.).abs() < 1e-10);
    }
    #[test]
    fn pass_requires_a_teammate_and_possession() {
        let mut s = scene();
        s.action = "pass".into();
        assert!(!calculate(&s).unwrap().legal);
        s.players[1].team = 0;
        assert!(calculate(&s).unwrap().legal);
        s.ball = 2;
        assert!(!calculate(&s).unwrap().legal);
        s.players[1].x = s.players[0].x;
        s.players[1].y = s.players[0].y;
        assert!(calculate(&s).is_err());
    }
    #[test]
    fn occupied_targets_respect_play_and_team() {
        let mut s = scene();
        s.players[1].x = 10;
        s.action = "dribble".into();
        s.target = [s.players[1].x, s.players[1].y];
        let r = calculate(&s).unwrap();
        assert!(r.legal);
        assert_eq!(r.contests.len(), 1);
        assert_eq!(r.contests[0].players, vec![s.players[1].id]);
        assert_eq!(r.contests[0].attack_potential, 100);
        assert_eq!(r.contests[0].defence_potential, 100);
        s.players[1].team = s.players[0].team;
        assert!(!calculate(&s).unwrap().legal);
        s.action = "lofted".into();
        s.players[1].x = 11;
        s.target = [11, 3];
        assert!(calculate(&s).unwrap().legal);
        s.players[1].team = 1 - s.players[0].team;
        assert!(!calculate(&s).unwrap().legal);
        s.target = [11, 2];
        assert!(!calculate(&s).unwrap().legal);
        // The rule also applies when the away team has possession.
        for p in &mut s.players {
            p.team = 1 - p.team;
        }
        s.target = [11, 3];
        assert!(!calculate(&s).unwrap().legal);
    }
    #[test]
    fn lofted_threshold_and_probability_mass() {
        let mut s = scene();
        s.players[1].team = 0;
        s.action = "lofted".into();
        s.players[0].attributes[1] = 25.;
        let r = calculate(&s).unwrap();
        assert!(r.legal);
        assert!((r.success - 25. / 48.).abs() < 1e-10);
        assert!((r.outcomes.iter().map(|o| o.probability).sum::<f64>() - 1.).abs() < 1e-10);
        s.target = [10, 3];
        assert!(!calculate(&s).unwrap().legal);
    }
    #[test]
    fn reduced_plus_uses_giftedness_and_fractional_match_values() {
        assert_eq!(minimum(100, "reduced_plus", 5), 60);
        assert_eq!(max_roll(13.5 - 1e-12), 14);
        assert_eq!(minimum(25, "reduced", 0), 8);
        let mut s = scene();
        s.players[0].attributes = [0.15, 1., 13.5, 1.];
        assert!(calculate(&s).unwrap().legal);
        s.players[0].attributes[0] = 0.;
        assert!(calculate(&s).is_err());
    }
    #[test]
    fn energy_and_weather_apply_to_both_sides_once() {
        let mut s = scene();
        s.action = "tackle".into();
        s.actor = 2;
        s.players[0].x = 10;
        s.target = [10, 3];
        let full = calculate(&s).unwrap();
        assert!((full.success - 50. / 99.).abs() < 1e-10);
        s.players[1].energy = 25.;
        let tired = calculate(&s).unwrap();
        assert_eq!(tired.contests[0].attack, 49.);
        assert_eq!(tired.contests[0].defence, 99.);
        assert!(tired.success < full.success);
        s.players[0].energy = 25.;
        let both = calculate(&s).unwrap();
        assert_eq!(both.contests[0].attack, 49.);
        assert_eq!(both.contests[0].defence, 49.);
        s.players[0].energy = 0.;
        assert_eq!(calculate(&s).unwrap().effective_attributes[&1], [0.; 4]);
        s.players[1].energy = f64::NAN;
        assert!(calculate(&s).is_err());
        assert_eq!(energy_factor(49.), 0.98);
        assert_eq!(energy_factor(50.), 1.);
        assert_eq!(energy_factor(100.), 1.);
    }
    #[test]
    fn rain_pass_uses_fatigued_passing_and_live_round_trip() {
        let mut s = scene();
        s.action = "pass".into();
        s.players[1].team = 0;
        s.players[0].energy = 25.;
        s.weather = "rain".into();
        let r = calculate(&s).unwrap();
        assert_eq!(
            r.effective_attributes[&1],
            [50., 0.3_f32 as f64 * 100., 50., 50.]
        );
        assert_eq!(
            r.effective_attributes[&2],
            [100., 0.6_f32 as f64 * 100., 100., 100.]
        );
        let imported_current = 33.5;
        let neutral = imported_current / (energy_factor(25.) * weather_factor("rain", 1));
        assert!((neutral - 111.66666666666667).abs() < 1e-10);
        s.players[0].attributes[1] = neutral;
        assert!(
            (calculate(&s).unwrap().effective_attributes[&1][1] - imported_current).abs() < 0.00001
        );
        for weather in ["hot", "snow"] {
            s.weather = weather.into();
            assert!(
                (calculate(&s).unwrap().effective_attributes[&1][1] - neutral * 0.5).abs()
                    < 0.00001
            );
        }
        s.weather = "invalid".into();
        assert!(calculate(&s).is_err());
    }
}
