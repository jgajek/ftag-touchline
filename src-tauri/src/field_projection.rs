//! Bridge initialized native player values to the calculator's two player
//! models. Every baseline comes from this player, never the replaced player.
use crate::{
    discipline::Player,
    field_player,
    format::Result,
    match_attributes::Patch,
    play_calculator::{Footballer, SkillModifiers},
    roster::Value,
};

pub struct Context<'a> {
    pub weather: &'a str,
    pub genius_factor: f32,
    pub red_cards: u32,
    pub anger_rate: f32,
    pub recovery_days: f32,
    /// Computed from the whole rebuilt wall/support cohort.
    pub wall: bool,
    pub is_presser: bool,
}
/// Match the live reader's current-attribute representation after runtime
/// updates. Actual base attributes remain in the contact model.
pub(crate) fn attribute_projection(runtime: &Value, energy: f64, weather: &str) -> Result<([f64; 4], [f64; 4])> {
    let native = runtime.required("param")?;
    let base = runtime.required("base")?.required("param")?;
    let mut attributes = [0.; 4];
    let mut correction = [0.; 4];
    for (i, key) in ["prec", "pass", "atak", "cont"].iter().enumerate() {
        let observed = num(native, key)?;
        let factor = crate::play_calculator::energy_factor(energy)
            * crate::play_calculator::weather_factor(weather, i);
        attributes[i] = if factor > 0. { observed as f64 * 100. / factor }
            else { num(base, key)? as f64 * 100. };
        correction[i] = (observed - crate::native_math::base_attribute(attributes[i], energy, weather, i)) as f64 * 100.;
    }
    Ok((attributes, correction))
}
/// Overlay the state tracked by the replay before campaign saves/reloads.
/// Unchanged native metadata (including turn_p0) stays in the retained object;
/// the native reset_turn_p0 phase must update that member at its own boundary.
pub fn synchronize(
    runtime: &mut crate::roster::Runtime,
    identity: &crate::roster::Identity,
    p: &Footballer,
    n: &Player,
    weather: &str,
    genius_factor: f64,
) -> Result<()> {
    *runtime=synchronized(runtime,identity,p,n,weather,genius_factor)?;
    Ok(())
}
/// Build a staged replacement directly from the retained runtime. Callers
/// staging several players must not clone it before this function clones it.
pub(crate) fn synchronized(
    runtime:&crate::roster::Runtime,
    identity:&crate::roster::Identity,
    p:&Footballer,
    n:&Player,
    weather:&str,
    genius_factor:f64,
)->Result<crate::roster::Runtime> {
    if !["normal", "rain", "snow", "hot"].contains(&weather)
        || !genius_factor.is_finite()
        || genius_factor <= 0.
        || n.card > 2
    {
        return Err("Invalid native synchronization environment/status".into());
    }
    if p.id != identity.field_id
        || n.id != p.id
        || n.team != p.team
        || p.id / 100 != p.team as u32
        || p.id % 100 == 0
        || p.id % 100 > 11
        || p.team > 1
    {
        return Err("Inconsistent native runtime synchronization identity".into());
    }
    if !p.energy.is_finite()
        || !(0. ..=100.).contains(&p.energy)
        || !p.max_energy.is_finite()
        || p.max_energy <= 0.
        || identity.class_exp.iter().any(|v| !v.is_finite())
        || !identity.success_count.is_finite()
    {
        return Err("Invalid native runtime synchronization state".into());
    }
    let model = n
        .attribute_model
        .as_ref()
        .ok_or("Missing projected native attribute model")?;
    let skill = p
        .skill_modifiers
        .as_ref()
        .ok_or("Missing projected native skill modifiers")?;
    let mut next = runtime.clone();
    if let Some(abilities) = &n.ability_state {
        next.values.put("skill_info", abilities.required("skill_info")?.clone())?;
    }
    let number = |v: f32| -> Result<Value> {
        if !v.is_finite() {
            Err("Invalid native runtime synchronized number".into())
        } else {
            Ok(Value::Number(v as f64))
        }
    };
    for (key, v) in [
        ("id", (p.id % 100 - 1) as f32),
        ("team", p.team as f32),
        ("manage_id", identity.manage_id as f32),
        ("link_id", identity.link_id as f32),
        ("energy", p.energy as f32),
        ("max_energy", p.max_energy as f32),
        ("genius", p.giftedness as f32),
        ("card", n.card as f32),
        ("card0", n.card_risk),
        ("trauma", f32::from(n.injured)),
        ("on", f32::from(!n.unavailable)),
        ("offside", f32::from(n.offside)),
        ("reject_ball", f32::from(n.reject_ball)),
        ("energy_bonus", n.energy_bonus),
        ("team_turn", f32::from(model.team_turn)),
        ("has_ball", f32::from(model.has_ball)),
        ("potential", skill.base as f32),
        (
            "action_energy",
            n.action_energy
                .ok_or("Missing projected native action energy")?,
        ),
        ("action_viol", n.action_violation),
        ("luck_bonus", n.luck_bonus as f32),
        ("weak_skill", n.weak_skill as f32),
        ("success_count", identity.success_count),
    ] {
        next.values.put(key, number(v)?)?;
    }
    next.values
        .put("p", Value::Vector(vec![p.x as f32, p.y as f32]))?;
    next.values.put(
        "p0",
        n.start_position
            .map(|v| Value::Vector(vec![v[0] as f32, v[1] as f32]))
            .unwrap_or(Value::Null),
    )?;
    next.values.put("name", Value::Text(p.name.clone()))?;
    next.values.put(
        "role",
        Value::Text(n.role.clone().ok_or("Missing projected native role")?),
    )?;
    next.values
        .put("class_exp", Value::Vector(identity.class_exp.clone()))?;
    for (i, key) in ["prec", "pass", "atak", "cont"].iter().enumerate() {
        next.values
            .member_mut("base")
            .ok_or("Missing native base")?
            .member_mut("param")
            .ok_or("Missing native base attributes")?
            .put(key, number((model.base[i] / 100.) as f32)?)?;
        next.values
            .member_mut("param")
            .ok_or("Missing native current attributes")?
            .put(
                key,
                number(
                    (crate::play_calculator::effective_attributes(p, weather)[i] / 100.) as f32,
                )?,
            )?;
    }
    for (kind, short, id) in field_player::ability_catalog() {
        next.values
            .member_mut(kind)
            .ok_or("Missing native active abilities")?
            .put(
                short,
                number(p.abilities.get(id).copied().unwrap_or(0) as f32)?,
            )?;
    }
    if p.energy < 50. {
        next.values
            .put("param_energy", Value::Vector(vec![1.; 4]))?;
    }
    let snow = if weather == "snow" {
        skill.snow_penalty.unwrap_or_else(|| {
            crate::native_math::snow_penalty(
                skill.base,
                skill.before_weather,
                p.energy,
                p.max_energy,
                genius_factor,
            )
        })
    } else {
        0.
    };
    let passive = skill.before_weather + skill.after_weather;
    next.values.put("action_skill", number(passive as f32)?)?;
    next.values.put(
        "action_skill_init",
        number((passive + skill.initial_only - snow) as f32)?,
    )?;
    if let Some(b) = &n.skill_baseline {
        next.values
            .put("potential_bonus", number(b.potential_bonus)?)?;
    }
    let anger = n
        .sporting_anger
        .as_ref()
        .ok_or("Missing projected native Motivation")?;
    anger.validate()?;
    for (key, v) in [
        ("luck", anger.progress),
        ("luck_factor", anger.factor),
        ("luck_dur_bonus", anger.duration_bonus as f32),
        ("luck_energy_loss", anger.energy_loss),
    ] {
        next.values.put(key, number(v)?)?;
    }
    next.patches = n
        .native_patches
        .clone()
        .ok_or("Missing projected native patches")?;
    // The replay currently holds newly performed Nutmeg additions in a separate
    // action-age ledger; place that final native patch after the existing list.
    if n.attribute_additions.iter().any(|v| *v != 0.) {
        next.patches.push(Patch {
            id: "kick_forward".into(),
            attribute_delta: n.attribute_additions,
            action_age: Some(n.nutmeg_actions as i32),
            modeled: true,
            ..Default::default()
        });
    }
    Ok(next)
}
fn num(v: &Value, key: &str) -> Result<f32> {
    v.required(key)?.number()
}
fn integer(v: &Value, key: &str, low: i32, high: i32) -> Result<i32> {
    let n = num(v, key)?;
    if n.fract() != 0. || n < low as f32 || n > high as f32 {
        return Err(format!("Invalid native projected {key}"));
    }
    Ok(n as i32)
}
fn flag(v: &Value, key: &str) -> bool {
    v.member(key).is_some_and(Value::truthy)
}
fn position(v: &Value, key: &str) -> Result<[i32; 2]> {
    let Value::Vector(v) = v.required(key)? else {
        return Err(format!("Missing native projected {key}"));
    };
    if v.len() != 2
        || v.iter()
            .any(|v| !v.is_finite() || v.fract() != 0. || v.abs() > 1000.)
    {
        return Err(format!("Invalid native projected {key}"));
    }
    Ok([v[0] as i32, v[1] as i32])
}
/// Input must have passed load_man_param, update_man and the required GK phase.
/// This does not perform a substitution or resolve stable links by itself.
pub fn project(runtime: &Value, c: Context<'_>, patches: &[Patch]) -> Result<(Footballer, Player)> {
    if !["normal", "rain", "snow", "hot"].contains(&c.weather)
        || !c.genius_factor.is_finite()
        || c.genius_factor <= 0.
        || !c.recovery_days.is_finite()
    {
        return Err("Invalid native projection environment".into());
    }
    if patches.iter().any(|p| !p.modeled) {
        return Err("Unsupported native projection patch".into());
    }
    let slot = integer(runtime, "id", 0, 10)? as u32;
    let team = integer(runtime, "team", 0, 1)? as u8;
    let id = team as u32 * 100 + slot + 1;
    let giftedness = integer(runtime, "genius", 0, 5)? as u8;
    let card = integer(runtime, "card", 0, 2)? as u8;
    let model = field_player::attribute_model(runtime, c.red_cards)?;
    let at = position(runtime, "p")?;
    let start = position(runtime, "p0")?;
    let energy = num(runtime, "energy")? as f64;
    let max_energy = num(runtime, "max_energy")? as f64;
    if !(0. ..=100.).contains(&energy) || max_energy <= 0. {
        return Err("Invalid native projected energy".into());
    }
    let class = if model.tier == 0 {
        "?".into()
    } else if model.tier == 1 {
        match model.class.as_str() {
            "gk" => "G",
            "df" => "D",
            "mf" => "M",
            "fw" => "F",
            _ => return Err("Inconsistent native basic projected class".into()),
        }
        .into()
    } else {
        model.class.to_uppercase()
    };
    let mut abilities = std::collections::BTreeMap::new();
    for (kind, short, id) in field_player::ability_catalog() {
        if let Some(v) = runtime.required(kind)?.member(short) {
            let rank = v.number()?;
            if rank > 0. && rank <= 10. {
                abilities.insert(id.to_string(), rank as u8);
            }
        }
    }
    let (attributes, correction) = attribute_projection(runtime, energy, c.weather)?;
    let nation = runtime.required("nation_skill")?;
    let before = if flag(nation, "special") {
        c.genius_factor
    } else {
        0.
    } as f64;
    let initial = num(runtime, "action_skill_init")? as f64;
    let passive = num(runtime, "action_skill")? as f64;
    let snow = if c.weather == "snow" {
        (passive - patches.iter().map(|p| p.passive_skill_delta).sum::<f64>())
            - (initial - patches.iter().map(|p| p.initial_skill_delta).sum::<f64>())
    } else {
        0.
    };
    if !snow.is_finite() || !(0. ..=1000.).contains(&snow) {
        return Err("Invalid native projected snow penalty".into());
    }
    let baseline = crate::skill_state::Baseline {
        before_weather: before as f32,
        potential_bonus: num(runtime, "potential_bonus")?,
    };
    baseline.validate()?;
    let anger = crate::sporting_anger::State {
        progress: num(runtime, "luck")?,
        factor: num(runtime, "luck_factor")?,
        rate: c.anger_rate,
        duration_bonus: integer(runtime, "luck_dur_bonus", -1000, 1000)?,
        energy_loss: num(runtime, "luck_energy_loss")?,
    };
    anger.validate()?;
    let player = Footballer {
        id,
        name: runtime
            .required("name")?
            .text()
            .ok_or("Missing native projected name")?
            .into(),
        team,
        x: at[0],
        y: at[1],
        class,
        attributes,
        giftedness,
        skill_modifiers: Some(SkillModifiers {
            base: num(runtime, "potential")? as f64,
            before_weather: before,
            after_weather: passive - before,
            initial_only: initial - passive + snow,
            snow_penalty: Some(snow),
        }),
        head_class_bonus_included: model.class == "cf"
            && crate::match_attributes::class_zone("cf", team, at),
        energy,
        max_energy,
        abilities,
        class_active: true,
        goalkeeper: Some(model.goalkeeper),
        post_condition_attributes: correction,
        wall: c.wall,
    };
    let tree = runtime.required("tree")?;
    let skills = runtime.required("skill")?;
    let control = patches
        .iter()
        .any(|p| ["control", "strong_control"].contains(&p.id.as_str()));
    let capture_bonus = if flag(nation, "capture") {
        ((model.base[2] / 100.) as f32 * 0.3) as f64 * 100.
    } else {
        0.
    };
    let contact = Player {
        ability_state: None,
        pressing_cache_known: false,
        id,
        team,
        position: at,
        energy: energy as f32,
        card_risk: num(runtime, "card0")?,
        card,
        action_violation: num(runtime, "action_viol")?,
        stamina_card: flag(tree, "card"),
        stamina_trauma: flag(tree, "trauma"),
        control_patch: control,
        rainbow_feint: flag(skills, "atr"),
        cannon_shot: flag(skills, "cnk"),
        centre_forward: model.class == "cf",
        injured: flag(runtime, "trauma"),
        recovery_days: c.recovery_days,
        unavailable: num(runtime, "on")? == 0.,
        offside: flag(runtime, "offside"),
        reject_ball: flag(runtime, "reject_ball"),
        role: Some(
            runtime
                .required("role")?
                .text()
                .ok_or("Missing native projected role")?
                .into(),
        ),
        action_energy: Some(num(runtime, "action_energy")?),
        energy_bonus: num(runtime, "energy_bonus")?,
        movement_blocked: patches
            .iter()
            .any(|p| p.id == "pressing_target" && p.blocks_movement),
        pressing_move_energy: patches
            .iter()
            .filter(|p| p.id == "pressing_target")
            .map(|p| p.pressing_move_energy)
            .sum(),
        capture_bonus,
        luck_bonus: integer(runtime, "luck_bonus", -1000, 1000)?,
        sporting_anger: Some(anger),
        weak_skill: integer(runtime, "weak_skill", -1000, 1000)?,
        is_presser: c.is_presser,
        wall: c.wall,
        base_attributes: Some(model.base),
        attribute_additions: [0.; 4],
        nutmeg_actions: 0,
        start_position: Some(start),
        attribute_model: Some(model),
        native_patches: Some(patches.to_vec()),
        skill_baseline: Some(baseline),
        enhanced_pressing: flag(nation, "pressing"),
        enhanced_control: flag(nation, "control"),
        nice_pass_nation: flag(nation, "nice_pass"),
        nice_lofted_pass_nation: flag(nation, "nice_lofted_pass"),
    };
    Ok((player, contact))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(v: f32) -> Value {
        Value::Number(v as f64)
    }
    fn object(rows: Vec<(&str, Value)>) -> Value {
        Value::Object(rows.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
    fn runtime() -> Value {
        let mut r = field_player::create(2, 0).unwrap();
        let campaign = object(vec![
            ("level", n(12.)),
            ("genius", n(2.)),
            ("look", Value::Null),
            ("nation", Value::Text("PL".into())),
            ("energy", n(100.)),
            ("class", n(3.)),
            ("class_star", n(2.)),
            ("param", Value::Vector(vec![73., 1., 24., 6.])),
            ("class2", object(vec![("a", Value::Text("cf".into()))])),
            (
                "tree",
                object(vec![
                    ("card", n(1.)),
                    ("trauma", n(1.)),
                    ("talent_bonus", n(1.)),
                ]),
            ),
            (
                "skill",
                object(vec![
                    (
                        "",
                        object(vec![
                            ("id", Value::Text("skill_cannon_kick".into())),
                            ("level", n(2.)),
                        ]),
                    ),
                    ("", Value::Null),
                ]),
            ),
        ]);
        field_player::load_parameters(
            &mut r,
            &campaign,
            None,
            field_player::Parameters {
                genius_factor: 3.,
                nation_definition: None,
                license_game: false,
            },
        )
        .unwrap();
        for key in ["p", "p0"] {
            r.put(key, Value::Vector(vec![9., 3.])).unwrap();
        }
        r.put("role", Value::Text("cf".into())).unwrap();
        r.put("name", Value::Text("Incoming".into())).unwrap();
        r
    }
    fn context(weather: &str) -> Context<'_> {
        Context {
            weather,
            genius_factor: 3.,
            red_cards: 0,
            anger_rate: 50.,
            recovery_days: 4.,
            wall: false,
            is_presser: false,
        }
    }
    #[test]
    fn synchronization_uses_projected_status_patches_positions_and_own_xp() {
        let mut raw = runtime();
        field_player::update_physics(&mut raw, "normal", 3., 0, &[]).unwrap();
        let (mut p, mut contact) = project(&raw, context("normal"), &[]).unwrap();
        let identity = crate::roster::Identity {
            field_id: p.id,
            manage_id: 7,
            link_id: 32,
            card: 0,
            injured: false,
            energy: 100.,
            position: [9, 3],
            start_position: Some([9, 3]),
            class_exp: vec![0.5; 13],
            success_count: 2.,
            fake_parameters: None,
            runtime: None,
        };
        let mut retained = crate::roster::Runtime {
            values: raw.into(),
            patches: vec![],
            nation_definition: None,
        };
        p.energy = 25.;
        p.x = 7;
        p.y = 1;
        p.post_condition_attributes[2] = 3.;
        contact.card = 1;
        contact.card_risk = 19.;
        contact.injured = true;
        contact.unavailable = true;
        contact.offside = true;
        contact.start_position = Some([8, 2]);
        contact.attribute_model.as_mut().unwrap().has_ball = true;
        contact.sporting_anger.as_mut().unwrap().progress = 42.;
        contact.attribute_additions[2] = 3.;
        contact.nutmeg_actions = 2;
        synchronize(&mut retained, &identity, &p, &contact, "normal", 3.).unwrap();
        assert_eq!(num(&retained.values, "energy").unwrap(), 25.);
        assert_eq!(num(&retained.values, "manage_id").unwrap(), 7.);
        assert_eq!(num(&retained.values, "card").unwrap(), 1.);
        assert_eq!(num(&retained.values, "card0").unwrap(), 19.);
        assert!(
            flag(&retained.values, "trauma")
                && flag(&retained.values, "offside")
                && flag(&retained.values, "has_ball")
        );
        assert!(!flag(&retained.values, "on"));
        assert_eq!(position(&retained.values, "p").unwrap(), [7, 1]);
        assert_eq!(position(&retained.values, "p0").unwrap(), [8, 2]);
        assert_eq!(
            retained.values.required("class_exp").unwrap(),
            &Value::Vector(vec![0.5; 13])
        );
        assert_eq!(num(&retained.values, "success_count").unwrap(), 2.);
        assert_eq!(num(&retained.values, "luck").unwrap(), 42.);
        assert_eq!(retained.patches.last().unwrap().action_age, Some(2));
        let observed =
            (crate::play_calculator::effective_attributes(&p, "normal")[2] / 100.) as f32;
        assert_eq!(
            num(retained.values.required("param").unwrap(), "atak")
                .unwrap()
                .to_bits(),
            observed.to_bits()
        );
        let before = serde_json::to_value(&retained).unwrap();
        contact.sporting_anger.as_mut().unwrap().factor = f32::NAN;
        assert!(synchronize(&mut retained, &identity, &p, &contact, "normal", 3.).is_err());
        assert_eq!(serde_json::to_value(&retained).unwrap(), before);
    }
    #[test]
    fn actual_native_display_value_survives_json_round_trip_bit_for_bit() {
        // This value was observed in the independent native projection audit.
        let native = 0.03f32 as f64 * 100.;
        let parsed: f64 = serde_json::from_str("2.9999999329447746").unwrap();
        assert_eq!(parsed.to_bits(), native.to_bits());
        let text = serde_json::to_string(&native).unwrap();
        assert_eq!(
            serde_json::from_str::<f64>(&text).unwrap().to_bits(),
            native.to_bits()
        );
    }
    #[test]
    fn initialized_player_projects_own_abilities_perks_identity_and_potential() {
        let mut r = runtime();
        field_player::update_physics(&mut r, "normal", 3., 0, &[]).unwrap();
        let (p, n) = project(&r, context("normal"), &[]).unwrap();
        assert_eq!(
            (p.id, p.team, p.name.as_str(), p.class.as_str()),
            (3, 0, "Incoming", "CF")
        );
        assert_eq!(p.abilities.get("skill_cannon_kick"), Some(&2));
        assert_eq!(p.abilities.get("skill_head_play"), Some(&1));
        assert_eq!(p.skill_modifiers.as_ref().unwrap().base, 14.);
        assert!(
            p.head_class_bonus_included
                && n.cannon_shot
                && n.centre_forward
                && n.stamina_card
                && n.stamina_trauma
        );
        assert_eq!(n.start_position, Some([9, 3]));
        assert_eq!(n.sporting_anger.as_ref().unwrap().progress, 0.);
        assert_eq!(
            n.base_attributes,
            n.attribute_model.as_ref().map(|m| m.base)
        );
        assert!(!n.injured && !n.unavailable && !n.control_patch && !n.wall && !n.is_presser);
    }
    #[test]
    fn zero_energy_and_rain_projection_preserve_native_attribute_bits() {
        for weather in ["normal", "rain", "snow", "hot"] {
            for energy in [0., 25., 50., 100.] {
                let mut r = runtime();
                r.put("energy", n(energy)).unwrap();
                let patches = vec![Patch {
                    modeled: true,
                    attribute_delta: [3.5, 0., -20., 5.],
                    ..Default::default()
                }];
                field_player::update_physics(&mut r, weather, 3., 0, &patches).unwrap();
                let (p, _) = project(&r, context(weather), &patches).unwrap();
                let effective = crate::play_calculator::effective_attributes(&p, weather);
                for (i, k) in ["prec", "pass", "atak", "cont"].iter().enumerate() {
                    assert_eq!(
                        ((effective[i] / 100.) as f32).to_bits(),
                        num(r.required("param").unwrap(), k).unwrap().to_bits(),
                        "{weather} {energy} {k}"
                    );
                }
            }
        }
    }
    #[test]
    fn projection_copies_native_status_and_requires_complete_own_initialization() {
        let mut r = runtime();
        for (key, v) in [
            ("card", 2.),
            ("card0", 36.),
            ("on", 0.),
            ("trauma", 1.),
            ("offside", 1.),
            ("reject_ball", 1.),
            ("luck", 47.),
            ("luck_dur_bonus", 3.),
            ("energy_bonus", 6.),
        ] {
            r.put(key, n(v)).unwrap();
        }
        let patches = vec![Patch {
            id: "control".into(),
            modeled: true,
            ..Default::default()
        }];
        field_player::update_physics(&mut r, "rain", 3., 0, &patches).unwrap();
        let mut c = context("rain");
        c.wall = true;
        c.is_presser = true;
        let (p, n) = project(&r, c, &patches).unwrap();
        assert!(
            n.injured
                && n.unavailable
                && n.offside
                && n.reject_ball
                && n.control_patch
                && n.wall
                && n.is_presser
                && p.wall
        );
        assert_eq!(
            (
                n.card,
                n.card_risk,
                n.action_violation,
                n.recovery_days,
                n.energy_bonus
            ),
            (2, 36., 15., 4., 6.)
        );
        assert_eq!(n.sporting_anger.unwrap().duration_bonus, 3);
        r.put("p0", Value::Null).unwrap();
        assert!(project(&r, context("rain"), &patches).is_err());
    }
}
