//! Installed AI capture/capture_gk/hard_tackle/roll_up eligibility, origin
//! generation, preliminary chances and trace callbacks. No sampled outcomes or
//! human objective weights are used in this opponent-policy component.
use crate::{
    format::Result,
    native_ai_map::{attributes, position, Map, Move},
    native_ai_skill as skill,
    roster::Value,
};
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-capture.json"))
            .expect("installed AI capture definitions")
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Capture,
    Keeper,
    HardTackle,
    RollUp,
}
impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Self::Capture => "capture",
            Self::Keeper => "capture_gk",
            Self::HardTackle => "hard_tackle",
            Self::RollUp => "roll_up",
        }
    }
    fn parameters(self) -> &'static serde_json::Value {
        match self {
            Self::RollUp => &rules()["roll_up"],
            _ => &rules()["actions"][match self {
                Self::Capture => "action_capture",
                Self::Keeper => "action_capture_gk",
                Self::HardTackle => "action_hard_tackle",
                _ => unreachable!(),
            }],
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub ball_carrier: usize,
    pub ball_position: [i32; 2],
    pub ball_hand: bool,
    pub capture_gk_used: bool,
    pub enemy_help: bool,
    pub red_cards: u32,
    pub enable_skill: bool,
}
impl Context {
    pub fn from_match(map: &Map, c: &crate::discipline::Captured) -> Result<Option<Self>> {
        let own = map.own_team as usize;
        if own > 1 {
            return Err("Invalid native AI capture team".into());
        }
        let slot = c.restarts[1 - own].ball_slot;
        if !(-1..=10).contains(&slot) {
            return Err("Invalid native AI capture ball slot".into());
        }
        if slot < 0 {
            return Ok(None);
        }
        let id = (1 - own) as u32 * 100 + slot as u32 + 1;
        let ball_carrier = map
            .players
            .iter()
            .position(|m| m.field_id == id)
            .ok_or("Missing native AI captured ball carrier")?;
        let own_team = &c.restarts[own];
        let red_cards = crate::roster::red_card_count(
            &own_team
                .roster
                .as_ref()
                .and_then(|r| r.statistics.as_ref())
                .ok_or("Missing native AI capture team statistics")?
                .trace,
        )?;
        Ok(Some(Self {
            ball_carrier,
            ball_position: position(&map.players[ball_carrier].values)?,
            ball_hand: c.ball_hand,
            capture_gk_used: own_team
                .capture_gk_used
                .ok_or("Native keeper-tackle use was not captured")?,
            enemy_help: c.restarts[1 - own]
                .support
                .as_ref()
                .ok_or("Native capture support state was not captured")?
                .help
                .is_some(),
            red_cards,
            enable_skill: crate::native_ai::time_info(c, map.own_team)?.enable_skill,
        }))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Origin {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub offset: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub action: Action,
    pub origin: Origin,
    pub chance: f32,
    pub bonus: f32,
    pub free: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Estimate {
    pub chance: f32,
    pub extra: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Npc {
    pub potential: f32,
    pub extra: f32,
    pub card_level: u8,
}
fn man(map: &Map, index: usize) -> Result<&Value> {
    Ok(&map
        .players
        .get(index)
        .ok_or("Missing native AI capture player")?
        .values)
}
fn scalar(v: &Value, key: &str) -> Result<f32> {
    v.required(key)?.number()
}
fn valid(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
fn check_context(map: &Map, actor: usize, c: &Context) -> Result<()> {
    if map
        .players
        .get(actor)
        .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        || map
            .players
            .get(c.ball_carrier)
            .is_none_or(|m| m.field_id / 100 == map.own_team as u32)
        || !valid(c.ball_position)
    {
        return Err("Invalid native AI capture context".into());
    }
    Ok(())
}
fn protected(map: &Map, actor: usize, p: [i32; 2]) -> Result<bool> {
    let m = man(map, actor)?;
    if m.required("role")?.text() != Some("gk") {
        return Ok(false);
    }
    let goal = if map.players[actor].field_id / 100 == 0 {
        0
    } else {
        11
    };
    Ok(p == [goal, 3] || (p[0] == if goal == 0 { 1 } else { 10 } && (2..=4).contains(&p[1])))
}
/// Native reject callbacks return r=1 when an action is retained. Keeper mode
/// depends on the BALL's front-of-goal square, not on the keeper's own position.
pub fn eligible(map: &Map, actor: usize, action: Action, c: &Context) -> Result<bool> {
    check_context(map, actor, c)?;
    eligible_for_risk(map, actor, action, c)
}
/// capture_map filters actions even while a restart ball is outside the
/// field. The reject callbacks compare coordinates but do not index the ball
/// square; ordinary capture-origin generation still requires an in-field ball.
pub(crate) fn eligible_for_risk(map: &Map, actor: usize, action: Action, c: &Context) -> Result<bool> {
    if map.players.get(actor).is_none_or(|m|m.field_id/100 != map.own_team as u32)
        || map.players.get(c.ball_carrier).is_none_or(|m|m.field_id/100 == map.own_team as u32) {
        return Err("Invalid native capture-risk identity".into());
    }
    // merge.filter_action rejects every capture action while a keeper holds
    // the ball. Keep subsequent empty-route/pressing searches and RNG draws.
    if c.ball_hand {return Ok(false);}
    let m = man(map, actor)?;
    let keeper = m.required("role")?.text() == Some("gk");
    Ok(match action {
        Action::Capture | Action::Keeper => {
            let front = if map.players[actor].field_id / 100 == 0 {
                1
            } else {
                10
            };
            let gk_mode =
                keeper && c.ball_position[0] == front && (2..=4).contains(&c.ball_position[1]);
            gk_mode == (action == Action::Keeper)
                && !(action == Action::Keeper && c.capture_gk_used)
        }
        Action::HardTackle => !keeper && scalar(m, "luck_bonus")? != 0. && !c.enemy_help,
        Action::RollUp => !protected(map, actor, position(m)?)?,
    })
}
/// Native enum_capture/enum2_roll_up origins. Occupancy filtering for ordinary
/// capture origins is performed later by find_capture; roll-up enum2 retains it.
pub fn origins(
    map: &Map,
    actor: usize,
    action: Action,
    level: u8,
    c: &Context,
) -> Result<Vec<Origin>> {
    check_context(map, actor, c)?;
    if level > 2 {
        return Err("Invalid native capture origin level".into());
    }
    let at = position(man(map, actor)?)?;
    let ball = c.ball_position;
    let range = action.parameters()["range"].as_f64().unwrap() as i32;
    let mut points = vec![];
    if level == 0 {
        if (at[0] - ball[0]).abs().max((at[1] - ball[1]).abs()) <= range {
            points.push(at);
        }
    } else if level == 1 {
        for x in (ball[0] - range).max(1)..=(ball[0] + range).min(10) {
            for y in (ball[1] - range).max(0)..=(ball[1] + range).min(6) {
                let p = [x, y];
                if p != ball && p != at {
                    points.push(p);
                }
            }
        }
    }
    let mut result = vec![];
    for p0 in points {
        result.push(Origin {
            p0,
            p1: ball,
            offset: false,
        });
        if action == Action::RollUp && action.parameters()["offset"].as_f64().unwrap_or(0.) != 0. {
            let p1 = [
                ball[0] + (ball[0] - p0[0]).signum(),
                ball[1] + (ball[1] - p0[1]).signum(),
            ];
            if crate::play_calculator::playable_point(p1) && map.at(p1).is_none() {
                result.push(Origin {
                    p0,
                    p1,
                    offset: true,
                });
            }
        }
    }
    Ok(result)
}
pub fn hard_tackle_npc(map: &Map, actor: usize, red_cards: u32) -> Result<Npc> {
    let m = man(map, actor)?;
    let mut card_level = if red_cards > 1 {
        2
    } else if red_cards > 0 {
        1
    } else {
        0
    };
    if m.required("card")?.truthy() {
        card_level = 2;
    }
    let mut potential = crate::native_math::round(attributes(m)?[2] * 100.);
    if card_level == 0 {
        potential += rules()["actions"]["action_hard_tackle"]["v0"]
            .as_f64()
            .unwrap() as f32;
    }
    Ok(Npc {
        potential: potential.max(1.),
        extra: if card_level == 2 {
            rules()["hard_tackle"]["npc_card_level2"]["bonus"]
                .as_f64()
                .unwrap() as f32
        } else {
            0.
        },
        card_level,
    })
}
fn capture_attack(map: &Map, actor: usize) -> Result<f32> {
    let m = man(map, actor)?;
    let mut attack = attributes(m)?[2];
    if m.member("nation_skill")
        .and_then(|v| v.member("capture"))
        .is_some_and(Value::truthy)
    {
        attack += (scalar(m.required("base")?.required("param")?, "atak")?
            * rules()["strong_capture"]["v0"].as_f64().unwrap() as f32)
            / 100.;
    }
    Ok(crate::native_math::round(attack * 100.))
}
fn attribute_chance(map: &Map, attack: f32, carrier: usize) -> Result<f32> {
    let defence = crate::native_math::round(attributes(man(map, carrier)?)?[3] * 100.).max(1.);
    Ok((attack + 1.) / (attack + defence))
}
pub fn preliminary(
    map: &Map,
    actor: usize,
    action: Action,
    age: f32,
    c: &Context,
    local: Option<&skill::LocalContext>,
) -> Result<(f32, f32)> {
    check_context(map, actor, c)?;
    Ok(match action {
        Action::Capture | Action::Keeper => (
            attribute_chance(map, capture_attack(map, actor)?, c.ball_carrier)?,
            f32::from(action == Action::Keeper),
        ),
        Action::HardTackle => (
            attribute_chance(
                map,
                hard_tackle_npc(map, actor, c.red_cards)?.potential,
                c.ball_carrier,
            )?,
            0.,
        ),
        Action::RollUp => {
            let r = skill::chance(map, actor, c.ball_carrier, "rlu", age, local, &mut vec![])?;
            (r.chance, r.bonus)
        }
    })
}
/// find_capture's construction for one filtered action. Common availability,
/// ball ownership and remaining points are the caller's responsibility.
pub fn generate(
    map: &Map,
    actor: usize,
    action: Action,
    level: u8,
    age: f32,
    c: &Context,
    local: Option<&skill::LocalContext>,
) -> Result<Vec<Candidate>> {
    if !eligible(map, actor, action, c)? {
        return Ok(vec![]);
    }
    if action == Action::RollUp
        && (!c.enable_skill || scalar(man(map, actor)?.required("skill")?, "rlu")? == 0.)
    {
        return Ok(vec![]);
    }
    let at = position(man(map, actor)?)?;
    let origins = origins(map, actor, action, level, c)?
        .into_iter()
        .filter(|o| action == Action::RollUp || o.p0 == at || map.at(o.p0).is_none())
        .collect::<Vec<_>>();
    if origins.is_empty() {
        return Ok(vec![]);
    }
    let (chance, bonus) = preliminary(map, actor, action, age, c, local)?;
    Ok(origins
        .into_iter()
        .map(|origin| Candidate {
            action,
            origin,
            chance,
            bonus,
            free: f32::from(action == Action::Keeper),
        })
        .collect())
}
pub fn trace(
    map: &mut Map,
    candidate: Candidate,
    focal_player: usize,
    age: f32,
    c: &Context,
    local: Option<&skill::LocalContext>,
) -> Result<Estimate> {
    let o = candidate.origin;
    if !valid(o.p0) || !valid(o.p1) {
        return Err("Invalid native capture trace coordinates".into());
    }
    let actor = map.at(o.p0).ok_or("Missing native capture trace actor")?;
    // ai_action_capture.trace_capture/trace_roll_up read info.map[item.p].param,
    // not base.man. With opposing occupancy the later map entry can therefore
    // be an enemy, although find_capture retained the own player's current p.
    // A preceding trace movement can leave no own co-occupant at that square.
    // base.man remains the friendly focal player: validate that context rather
    // than imposing a team restriction on the callback's map reference.
    let context_actor = if cfg!(feature = "native-opposing-occupancy") { focal_player } else { actor };
    check_context(map, context_actor, c)?;
    if candidate.action == Action::RollUp {
        if o.offset && map.at(o.p1).is_some() {
            return Ok(Estimate {
                chance: -1.,
                extra: 0.,
            });
        }
        let mut chance =
            skill::chance(map, actor, c.ball_carrier, "rlu", age, local, &mut vec![])?.chance;
        let mut other = None;
        for p in crate::movement::trace(o.p0, o.p1) {
            if let Some(i) = map.at(p) {
                if map.players[i].field_id / 100 != map.own_team as u32 {
                    other = Some(i);
                }
            }
        }
        let other = other.ok_or("Native slide-tackle trace has no opposing route player")?;
        let other_pos = position(man(map, other)?)?;
        map.queue(Move::new(actor, position(man(map, actor)?)?, o.p1, true))?;
        if o.p1 == other_pos {
            map.queue(Move::new(other, other_pos, o.p0, true))?;
        } else {
            chance *= crate::native_ai_movement::cd_capture_chance(map, actor, o.p1, &[other_pos])?;
        }
        return Ok(Estimate { chance, extra: 0. });
    }
    if candidate.action == Action::HardTackle && !skill::luck(map, actor, age)? {
        return Ok(Estimate {
            chance: -1.,
            extra: 0.,
        });
    }
    let chance = attribute_chance(map, capture_attack(map, actor)?, c.ball_carrier)?;
    let mut extra = 0.;
    if candidate.action == Action::HardTackle {
        extra = hard_tackle_npc(map, focal_player, c.red_cards)?.extra;
        if chance
            < rules()["hard_tackle"]["npc_low_chance"]["chance"]
                .as_f64()
                .unwrap() as f32
        {
            extra += rules()["hard_tackle"]["npc_low_chance"]["bonus"]
                .as_f64()
                .unwrap() as f32;
        }
    }
    if candidate.action != Action::Keeper {
        let other = map
            .at(o.p1)
            .ok_or("Missing native capture displacement target")?;
        map.queue(Move::new(other, position(man(map, other)?)?, o.p0, true))?;
        map.queue(Move::new(actor, position(man(map, actor)?)?, o.p1, false))?;
    }
    Ok(Estimate { chance, extra })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_map::Man;
    fn man(team: u8, slot: usize, p: [i32; 2], class: &str) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text(class.into())).unwrap();
        values
            .put(
                "role",
                Value::Text(if class == "gk" { "gk" } else { "mf" }.into()),
            )
            .unwrap();
        values.put("energy", Value::Number(100.)).unwrap();
        values.put("potential", Value::Number(10.)).unwrap();
        for key in ["prec", "pass", "atak", "cont"] {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
            values
                .member_mut("base")
                .unwrap()
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
        }
        for (kind, short, _) in crate::field_player::ability_catalog() {
            values
                .member_mut(kind)
                .unwrap()
                .put(short, Value::Number(0.))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    fn context() -> Context {
        Context {
            ball_carrier: 1,
            ball_position: [8, 3],
            ball_hand: false, capture_gk_used: false,
            enemy_help: false,
            red_cards: 0,
            enable_skill: true,
        }
    }
    #[test]
    fn held_goalkeeper_ball_filters_every_native_capture_action() {
        let map=sample();
        let mut c=context();c.ball_hand=true;
        for action in [Action::Capture,Action::Keeper,Action::HardTackle,Action::RollUp] {
            assert!(!eligible(&map,0,action,&c).unwrap());
        }
    }
    fn sample() -> Map {
        let mut a = man(0, 0, [7, 3], "cm");
        a.values
            .member_mut("skill")
            .unwrap()
            .put("rlu", Value::Number(2.))
            .unwrap();
        Map::new(vec![a, man(1, 0, [8, 3], "cm")], 0).unwrap()
    }
    #[test]
    fn overlapping_capture_trace_uses_native_map_alias_only_when_enabled() {
        let mut map = Map::new(vec![man(0, 0, [8, 3], "cm"), man(1, 0, [8, 3], "cm")], 0).unwrap();
        map.players[1].values.member_mut("param").unwrap()
            .put("atak", Value::Number(3.)).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let generated = generate(&map, 0, Action::Capture, 0, 0., &context(), None).unwrap();
        assert_eq!(generated.len(), 1);
        let result = trace(&mut map, generated[0], 0, 0., &context(), None);
        if cfg!(feature = "native-opposing-occupancy") {
            assert_eq!(result.unwrap().chance, 301f32 / 400.);
            assert_eq!(map.moves.iter().map(|m| m.player).collect::<Vec<_>>(), [1, 1]);
            map.update().unwrap();
            map.revert(None).unwrap();
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        } else {
            assert_eq!(result.unwrap_err().to_string(), "Invalid native AI capture context");
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
        // The native callback also reads a foreign origin after prior moves
        // remove its own co-occupant. It retains the friendly base.man context.
        let mut map = sample();
        let result=trace(&mut map, candidate(Action::Capture, [8, 3], [8, 3], false), 0, 0., &context(), None);
        assert_eq!(result.is_ok(),cfg!(feature="native-opposing-occupancy"));
        let mut map=sample();
        assert!(trace(&mut map,candidate(Action::Capture,[8,3],[8,3],false),1,0.,&context(),None).is_err());
    }
    fn candidate(action: Action, p0: [i32; 2], p1: [i32; 2], offset: bool) -> Candidate {
        Candidate {
            action,
            origin: Origin { p0, p1, offset },
            chance: 1.,
            bonus: f32::from(matches!(action, Action::Keeper | Action::RollUp)),
            free: f32::from(action == Action::Keeper),
        }
    }
    #[test]
    fn native_origin_order_filters_ordinary_occupied_squares_but_preserves_enum2_origins() {
        let map = sample();
        let c = context();
        let list = origins(&map, 0, Action::Capture, 1, &c).unwrap();
        assert_eq!(
            list.iter().map(|o| o.p0).collect::<Vec<_>>(),
            [[7, 2], [7, 4], [8, 2], [8, 4], [9, 2], [9, 3], [9, 4]]
        );
        let mut players = map.players.clone();
        players.insert(1, man(0, 1, [7, 2], "cm"));
        let map = Map::new(players, 0).unwrap();
        let c = Context {
            ball_carrier: 2,
            ..c
        };
        assert!(!generate(&map, 0, Action::Capture, 1, 0., &c, None)
            .unwrap()
            .iter()
            .any(|c| c.origin.p0 == [7, 2]));
        assert!(generate(&map, 0, Action::RollUp, 1, 0., &c, None)
            .unwrap()
            .iter()
            .any(|c| c.origin.p0 == [7, 2]));
        assert!(origins(&map, 0, Action::RollUp, 2, &c).unwrap().is_empty());
    }
    #[test]
    fn keeper_mode_uses_ball_location_and_retains_both_bonus_and_free_flags() {
        for team in 0..2 {
            let front = if team == 0 { 1 } else { 10 };
            let goal = if team == 0 { 0 } else { 11 };
            let map = Map::new(
                vec![
                    man(team, 0, [goal, 3], "gk"),
                    man(1 - team, 0, [front, 2], "cm"),
                ],
                team,
            )
            .unwrap();
            let mut c = Context {
                ball_position: [front, 2],
                ..context()
            };
            assert!(!eligible(&map, 0, Action::Capture, &c).unwrap());
            assert!(eligible(&map, 0, Action::Keeper, &c).unwrap());
            assert!(!eligible(&map, 0, Action::RollUp, &c).unwrap());
            let candidate = generate(&map, 0, Action::Keeper, 0, 0., &c, None).unwrap()[0];
            assert_eq!((candidate.bonus, candidate.free), (1., 1.));
            c.capture_gk_used = true;
            assert!(!eligible(&map, 0, Action::Keeper, &c).unwrap());
            c.ball_position = [front + if team == 0 { 1 } else { -1 }, 2];
            assert!(eligible(&map, 0, Action::Capture, &c).unwrap());
        }
    }
    #[test]
    fn normal_capture_displaces_target_first_and_disables_only_captor() {
        let mut map = sample();
        let before = serde_json::to_value(&map).unwrap();
        let r = trace(
            &mut map,
            candidate(Action::Capture, [7, 3], [8, 3], false),
            0,
            0.,
            &context(),
            None,
        )
        .unwrap();
        assert_eq!(r.chance, 101f32 / 200.);
        assert_eq!(
            map.moves.iter().map(|m| m.player).collect::<Vec<_>>(),
            [1, 0]
        );
        map.update().unwrap();
        assert_eq!(map.at([8, 3]), Some(0));
        assert_eq!(map.at([7, 3]), Some(1));
        assert!(!man_on(&map, 0));
        assert!(man_on(&map, 1));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    fn man_on(map: &Map, i: usize) -> bool {
        map.players[i].values.required("on").unwrap().truthy()
    }
    #[test]
    fn keeper_capture_does_not_queue_a_swap() {
        let mut map = Map::new(vec![man(0, 0, [0, 3], "gk"), man(1, 0, [1, 3], "cm")], 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let c = Context {
            ball_position: [1, 3],
            ..context()
        };
        let candidate = generate(&map, 0, Action::Keeper, 0, 0., &c, None).unwrap()[0];
        assert_eq!(
            trace(&mut map, candidate, 0, 0., &c, None).unwrap().chance,
            101f32 / 200.
        );
        assert!(map.moves.is_empty());
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn national_capture_bonus_uses_base_attack_addition_before_rounding() {
        let mut map = sample();
        let a = &mut map.players[0].values;
        a.member_mut("nation_skill")
            .unwrap()
            .put("capture", Value::Number(1.))
            .unwrap();
        a.member_mut("param")
            .unwrap()
            .put("atak", Value::Number(0.5))
            .unwrap();
        a.member_mut("base")
            .unwrap()
            .member_mut("param")
            .unwrap()
            .put("atak", Value::Number(5.))
            .unwrap();
        assert_eq!(
            preliminary(&map, 0, Action::Capture, 0., &context(), None)
                .unwrap()
                .0,
            201f32 / 300.
        );
    }
    #[test]
    fn hard_tackle_preliminary_boost_and_trace_estimate_are_deliberately_distinct() {
        let mut map = sample();
        map.players[0]
            .values
            .put("luck_bonus", Value::Number(1.))
            .unwrap();
        let mut c = context();
        assert!(eligible(&map, 0, Action::HardTackle, &c).unwrap());
        assert_eq!(
            preliminary(&map, 0, Action::HardTackle, 0., &c, None)
                .unwrap()
                .0,
            121f32 / 220.
        );
        let r = trace(
            &mut map,
            candidate(Action::HardTackle, [7, 3], [8, 3], false),
            0,
            0.,
            &c,
            None,
        )
        .unwrap();
        assert_eq!((r.chance, r.extra), (101f32 / 200., 0.));
        map.revert(None).unwrap();
        c.red_cards = 1;
        assert_eq!(hard_tackle_npc(&map, 0, 1).unwrap().potential, 100.);
        assert_eq!(hard_tackle_npc(&map, 0, 1).unwrap().extra, 0.);
        c.enemy_help = true;
        assert!(!eligible(&map, 0, Action::HardTackle, &c).unwrap());
        map.players[0]
            .values
            .put("luck_bonus", Value::Number(0.))
            .unwrap();
        c.enemy_help = false;
        assert!(!eligible(&map, 0, Action::HardTackle, &c).unwrap());
    }
    #[test]
    fn hard_trace_uses_focal_card_penalty_and_rejects_expired_luck_without_moves() {
        let mut a = man(0, 0, [7, 3], "cm");
        a.values.put("luck_bonus", Value::Number(1.)).unwrap();
        a.values
            .member_mut("param")
            .unwrap()
            .put("atak", Value::Number(0.1))
            .unwrap();
        a.values
            .put(
                "patch",
                Value::Object(vec![(
                    String::new(),
                    Value::Object(vec![
                        ("id".into(), Value::Text("luck".into())),
                        ("action_age".into(), Value::Number(1.)),
                    ]),
                )]),
            )
            .unwrap();
        let mut focus = man(0, 1, [6, 2], "cm");
        focus.values.put("card", Value::Number(1.)).unwrap();
        let mut map = Map::new(vec![a, focus, man(1, 0, [8, 3], "cm")], 0).unwrap();
        let c = Context {
            ball_carrier: 2,
            ..context()
        };
        let candidate = candidate(Action::HardTackle, [7, 3], [8, 3], false);
        let r = trace(&mut map, candidate, 1, 0., &c, None).unwrap();
        assert_eq!(r.extra, -140.);
        map.revert(None).unwrap();
        assert_eq!(
            trace(&mut map, candidate, 1, 1., &c, None).unwrap().chance,
            -1.
        );
        assert!(map.moves.is_empty());
    }
    #[test]
    fn slide_tackle_swaps_in_opposite_order_and_keeps_captor_available() {
        let mut map = sample();
        let before = serde_json::to_value(&map).unwrap();
        let candidate = generate(&map, 0, Action::RollUp, 0, 0., &context(), None)
            .unwrap()
            .into_iter()
            .find(|c| !c.origin.offset)
            .unwrap();
        let r = trace(&mut map, candidate, 0, 0., &context(), None).unwrap();
        let one = 11f32 / 20.;
        assert_eq!(r.chance, (one + one) - (one * one));
        assert_eq!(candidate.bonus, 1.);
        assert_eq!(
            map.moves.iter().map(|m| m.player).collect::<Vec<_>>(),
            [0, 1]
        );
        map.update().unwrap();
        assert_eq!(map.at([8, 3]), Some(0));
        assert!(man_on(&map, 0));
        assert!(man_on(&map, 1));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn slide_offset_excludes_displaced_carrier_from_cd_reactions_and_requires_free_destination() {
        let mut players = sample().players;
        players[1]
            .values
            .put("class", Value::Text("cd".into()))
            .unwrap();
        let mut cd = man(1, 1, [10, 2], "cd");
        cd.values
            .member_mut("param")
            .unwrap()
            .put("atak", Value::Number(2.))
            .unwrap();
        players.push(cd);
        let mut map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let candidate = generate(&map, 0, Action::RollUp, 0, 0., &context(), None)
            .unwrap()
            .into_iter()
            .find(|c| c.origin.offset)
            .unwrap();
        assert_eq!(candidate.origin.p1, [9, 3]);
        let r = trace(&mut map, candidate, 0, 0., &context(), None).unwrap();
        let one = 11f32 / 20.;
        assert_eq!(r.chance, ((one + one) - (one * one)) * (100f32 / 300.));
        assert_eq!(map.moves.len(), 1);
        map.update().unwrap();
        assert_eq!(map.at([9, 3]), Some(0));
        assert_eq!(map.at([8, 3]), Some(1));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        map.queue(Move::new(2, [10, 2], [9, 3], true)).unwrap();
        map.update().unwrap();
        let moves = map.moves.len();
        assert_eq!(
            trace(&mut map, candidate, 0, 0., &context(), None)
                .unwrap()
                .chance,
            -1.
        );
        assert_eq!(map.moves.len(), moves);
    }
    #[test]
    fn roll_up_filter_requires_both_learned_level_and_native_skill_enablement() {
        let map = sample();
        let c = Context {
            enable_skill: false,
            ..context()
        };
        assert!(generate(&map, 0, Action::RollUp, 0, 0., &c, None)
            .unwrap()
            .is_empty());
        let mut map = map;
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("rlu", Value::Number(0.))
            .unwrap();
        assert!(generate(&map, 0, Action::RollUp, 0, 0., &context(), None)
            .unwrap()
            .is_empty());
    }
}
