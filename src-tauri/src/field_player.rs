//! Nonvisual load_man_param from the installed field_team.script. This is the
//! base initializer, before update_man, patches, weather and goalkeeper updates.
//! Name formatting belongs to the caller. No predecessor's base is reused.
use crate::{format::Result, roster::Value};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Definitions {
    attributes: Vec<String>,
    skills: Vec<[String; 2]>,
    talents: Vec<[String; 2]>,
    classes: Vec<(String, Option<String>)>,
    genius_start: f32,
    max_special: f32,
    relax_energy: Vec<f32>,
    relax_potential: f32,
    relax_potential_hard: f32,
    important_duration: Vec<f32>,
    dm_intercept: f32,
    cf_head_play: f32,
    class_exp_length: usize,
    weather_energy: std::collections::BTreeMap<String, f32>,
    weather_violation: std::collections::BTreeMap<String, f32>,
    weak_param: f32,
    weak_skill: f32,
}
fn definitions() -> &'static Definitions {
    static DATA: OnceLock<Definitions> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/field-player-parameters.json"))
            .expect("installed field-player definitions")
    })
}
/// Portable prediction state excludes the `image` presentation subtree. A
/// substituted player's changed_list record can retain models, textures and UI
/// widgets there even though active-player records normally have no image.
/// Patches are imported separately as ordered modeled effects by the reader.
/// Every other field still passes through the strict native value decoder.
pub fn capture_runtime_fields<T>(
    fields: Vec<(String, T)>,
    mut read: impl FnMut(T) -> Result<Value>,
) -> Result<Value> {
    let mut out = Vec::with_capacity(fields.len());
    for (key, native) in fields {
        if key == "image" {
            continue;
        }
        let value = if key == "patch" {
            Value::Object(vec![])
        } else {
            read(native).map_err(|e| format!("{key}: {e}"))?
        };
        out.push((key, value));
    }
    Ok(Value::Object(out))
}
/// Match simulation needs the campaign player, not transfer ownership graphs.
/// `loan.owner` and `to_purchase` link through clubs' transfer lists back to
/// the player. Match scripts do not consume those ownership subtrees;
/// traversing them makes otherwise valid saved squads unreadable.
/// Keep every other field strict so unsupported gameplay data still fails loud.
pub fn capture_campaign_player_fields<T>(
    fields: Vec<(String, T)>,
    mut read: impl FnMut(T) -> Result<Value>,
) -> Result<Value> {
    let mut out = Vec::with_capacity(fields.len());
    for (key, native) in fields {
        if key=="loan" {
            // Preserve the advisory fact without following loan.owner back
            // through the cyclic club/transfer graph. Native code ignores it.
            out.push(("advisor_loan".into(),Value::Number(1.)));
            continue;
        }
        if key=="to_purchase" {
            continue;
        }
        out.push((
            key.clone(),
            read(native).map_err(|e| format!("{key}: {e}"))?,
        ));
    }
    Ok(Value::Object(out))
}
/// (native field, short key, game skill ID), including disabled definitions.
/// Shared with live import so prediction initialization and capture agree.
pub fn ability_catalog() -> Vec<(&'static str, &'static str, &'static str)> {
    let d = definitions();
    d.skills
        .iter()
        .map(|v| ("skill", v[1].as_str(), v[0].as_str()))
        .chain(
            d.talents
                .iter()
                .map(|v| ("talent", v[1].as_str(), v[0].as_str())),
        )
        .collect()
}
pub struct Parameters<'a> {
    pub genius_factor: f32,
    /// Already resolved by nation key in the captured nation_skill_def table.
    /// None means that the nation has no definition, not an unknown capture.
    pub nation_definition: Option<&'a Value>,
    pub license_game: bool,
}
/// field_team.create_man: native member order and independent empty containers.
/// Field ID here is the zero-based native slot, not the scene's public ID.
pub fn create(slot: usize, team: u8) -> Result<Value> {
    if slot >= 11 || team > 1 {
        return Err("Invalid native field-player identity".into());
    }
    let empty = || Value::Object(vec![]);
    let mut rows = vec![];
    let mut put = |key: &str, v| rows.push((key.into(), v));
    put("p", Value::Null);
    put("id", number(slot as f32));
    put("link_id", Value::Null);
    put("manage_id", number(-1.));
    put("team", number(team as f32));
    for key in [
        "name", "level", "genius", "look", "nation", "number", "p0", "turn_p0",
    ] {
        put(key, Value::Null);
    }
    for key in ["role", "class"] {
        put(key, Value::Text(String::new()));
    }
    put("class_star", number(0.));
    put("tree", Value::Null);
    for (key, v) in [
        ("energy", 0.),
        ("max_energy", 100.),
        ("energy_bonus", 0.),
        ("potential", 0.),
        ("potential_bonus", 0.),
        ("luck", 0.),
        ("luck_factor", 1.),
        ("luck_energy_loss", 0.),
        ("luck_dur_bonus", 0.),
        ("spec_bonus", 0.),
        ("trauma", 0.),
        ("card", 0.),
        ("card0", 0.),
        ("on", 1.),
        ("offside", 0.),
        ("reject_ball", 0.),
    ] {
        put(key, number(v));
    }
    for key in ["param", "skill", "talent", "skill2", "skill_info"] {
        put(key, empty());
    }
    put("potential_display", Value::Null);
    put(
        "param_energy",
        Value::Vector(vec![0.; definitions().attributes.len()]),
    );
    for key in [
        "luck_bonus",
        "weak_skill",
        "action_skill",
        "action_skill_init",
        "action_energy",
        "action_viol",
        "team_turn",
        "has_ball",
    ] {
        put(key, number(0.));
    }
    put(
        "base",
        Value::Object(
            ["param", "skill", "talent", "skill2", "skill_info"]
                .into_iter()
                .map(|k| (k.into(), empty()))
                .collect(),
        ),
    );
    put("fake_param", Value::Null);
    put("genius_f", Value::Null);
    put("fake_reveal", number(0.));
    put("nation_skill", empty());
    put("patch", empty());
    put("success_count", number(0.));
    put("class_exp", Value::Null);
    put("maxed_exp", Value::Null);
    put("param_bonus", empty());
    put("param_bonus_action", empty());
    Ok(Value::Object(rows))
}
/// load_man_pos only changes p0; current p and turn_p0 are assigned separately
/// by load_replace's predecessor-link logic.
pub fn load_position(runtime: &mut Value, campaign: &Value, team: u8) -> Result<()> {
    if team > 1 {
        return Err("Invalid native player-position team".into());
    }
    let [y, x] = campaign.placement()?;
    let p = if team == 0 { [x, y] } else { [11. - x, 6. - y] };
    runtime.put("p0", Value::Vector(p.to_vec()))
}

fn increment(v: &mut Value, key: &str) -> Result<()> {
    let old = optional_number(v, key)?;
    v.put(key, number(old + 1.))
}
fn append(v: &mut Value, key: &str, row: Value) -> Result<()> {
    let Value::Object(v) = v else {
        return Err("Expected mutable native ability list".into());
    };
    v.push((key.into(), row));
    Ok(())
}
fn bonus_info(id: &str, rank: f32, flag: Option<&str>) -> Value {
    let mut v = vec![
        ("id".into(), Value::Text(id.into())),
        ("level".into(), number(rank)),
    ];
    if let Some(flag) = flag {
        v.push((flag.into(), number(1.)));
    }
    Value::Object(v)
}
/// update_man's base copies, nationality grant and class talent additions.
/// Runs before patch callbacks and final skill clamps. In particular, a native
/// nationality duplicate boosts potential instead of granting another rank.
pub fn rebuild_abilities(runtime: &mut Value) -> Result<()> {
    let mut next = runtime.clone();
    for key in ["skill", "skill2", "talent", "skill_info"] {
        let v = next.required("base")?.required(key)?.clone();
        next.put(key, v)?;
    }
    let nation = next.required("nation_skill")?;
    if let Some(id) = nation.member("skill") {
        let id = id
            .text()
            .ok_or("Invalid native runtime nationality skill")?
            .to_owned();
        let (kind, short) = skill_target(&id)?;
        if !enabled(next.required("base")?.required(kind)?, short) {
            increment(next.member_mut(kind).unwrap(), short)?;
            append(
                next.member_mut("skill_info").unwrap(),
                &id,
                bonus_info(&id, 1., Some("bonus")),
            )?;
        }
    }
    let class = next
        .required("class")?
        .text()
        .ok_or("Invalid native ability class")?
        .to_owned();
    let team = next.required("team")?.number()?;
    if team != 0. && team != 1. {
        return Err("Invalid native ability team".into());
    }
    let Value::Vector(pos) = next.required("p")? else {
        return Err("Missing native ability position".into());
    };
    if pos.len() != 2 || pos.iter().any(|v| !v.is_finite() || v.fract() != 0.) {
        return Err("Invalid native ability position".into());
    }
    let zone =
        crate::match_attributes::class_zone(&class, team as u8, [pos[0] as i32, pos[1] as i32]);
    if zone
        && ((class == "dm" && definitions().dm_intercept != 0.)
            || (class == "cf" && definitions().cf_head_play != 0.))
    {
        let (short, id) = if class == "dm" {
            ("intercept", "skill_intercept")
        } else {
            ("head_play", "skill_head_play")
        };
        increment(next.member_mut("talent").unwrap(), short)?;
        let learned = enabled(next.required("base")?.required("talent")?, short);
        let info = next.member_mut("skill_info").unwrap();
        if learned {
            let skill = info
                .member_mut(id)
                .ok_or("Missing learned native class-bonus skill info")?;
            increment(skill, "level")?;
        } else if class == "dm" && info.member(id).is_some() {
            // Native DM replaces the nationality-granted entry, dropping bonus.
            info.put(id, bonus_info(id, 2., None))?;
        } else {
            // Native CF appends even if nationality already supplied this key.
            append(info, id, bonus_info(id, 1., Some("class_bonus")))?;
        }
    }
    *runtime = next;
    Ok(())
}
fn position(runtime: &Value) -> Result<[i32; 2]> {
    let Value::Vector(v) = runtime.required("p")? else {
        return Err("Missing native player position".into());
    };
    if v.len() != 2
        || v.iter()
            .any(|v| !v.is_finite() || v.fract() != 0. || v.abs() > 1000.)
    {
        return Err("Invalid native player position".into());
    }
    Ok([v[0] as i32, v[1] as i32])
}
/// Build the existing exact attribute pipeline from this player's OWN base.
pub fn attribute_model(
    runtime: &Value,
    red_cards: u32,
) -> Result<crate::match_attributes::NativeAttributes> {
    let base = runtime.required("base")?;
    let attributes = base.required("param")?;
    let mut values = [0.; 4];
    for (i, key) in definitions().attributes.iter().enumerate() {
        values[i] = attributes.required(key)?.number()? as f64 * 100.;
    }
    let star = runtime.required("class_star")?.number()?;
    let team = runtime.required("team")?.number()?;
    if star.fract() != 0. || !(0. ..=255.).contains(&star) || (team != 0. && team != 1.) {
        return Err("Invalid native attribute identity".into());
    }
    let nation = runtime.required("nation_skill")?;
    Ok(crate::match_attributes::NativeAttributes {
        base: values,
        class: runtime
            .required("class")?
            .text()
            .ok_or("Missing native attribute class")?
            .into(),
        tier: star as u8,
        goalkeeper: runtime.required("role")?.text() == Some("gk"),
        team: team as u8,
        position: position(runtime)?,
        team_turn: enabled(runtime, "team_turn"),
        has_ball: enabled(runtime, "has_ball"),
        interception: optional_number(base.required("talent")?, "intercept")? as u8,
        universal_nation: enabled(nation, "universal"),
        strong_flank_nation: enabled(nation, "strong_flank"),
        red_cards,
    })
}
/// update_man's prediction-relevant fields. Ordered modeled patch effects use
/// the shared native attribute pipeline; presentation-only param_bonus labels
/// are not produced here. No predecessor baselines or inverse clamps are used.
pub fn update_physics(
    runtime: &mut Value,
    weather: &str,
    gf: f32,
    red_cards: u32,
    patches: &[crate::match_attributes::Patch],
) -> Result<()> {
    if !["normal", "rain", "snow", "hot"].contains(&weather) || !gf.is_finite() || gf <= 0. {
        return Err("Invalid native player-update environment".into());
    }
    if patches.iter().any(|p| !p.modeled) {
        return Err("Unsupported native player-update patch".into());
    }
    let mut next = runtime.clone();
    rebuild_abilities(&mut next)?;
    let model = attribute_model(&next, red_cards)?;
    let energy = next.required("energy")?.number()?;
    let max_energy = next.required("max_energy")?.number()?;
    if max_energy <= 0. {
        return Err("Invalid native maximum energy".into());
    }
    let d = definitions();
    let params = model.with_patches(energy as f64, weather, patches);
    if params.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native player attributes after update".into());
    }
    next.put(
        "param",
        Value::Object(
            d.attributes
                .iter()
                .zip(params)
                .map(|(k, v)| (k.clone(), number((v / 100.) as f32)))
                .collect(),
        ),
    )?;
    // Native update_man begins with man.param_energy.clear, then marks the
    // weak-energy branch. A recovered player must lose the old fatigue flags.
    next.put("param_energy", Value::Vector(vec![
        if energy < d.weak_param {1.} else {0.}; d.attributes.len()
    ]))?;
    let mut initial = if enabled(next.required("nation_skill")?, "special") {
        gf
    } else {
        0.
    };
    let mut passive = initial;
    if weather == "snow" {
        initial -= crate::native_math::snow_penalty(
            next.required("potential")?.number()? as f64,
            initial as f64,
            energy as f64,
            max_energy as f64,
            gf as f64,
        ) as f32;
    }
    let focus = next.required("potential_bonus")?.number()?;
    initial += focus;
    passive += focus;
    let mut luck = 0i32;
    let mut action_energy = *d.weather_energy.get(weather).unwrap_or(&0.);
    for patch in patches {
        if patch
            .attribute_delta
            .iter()
            .chain([&patch.initial_skill_delta, &patch.passive_skill_delta])
            .any(|v| !v.is_finite())
            || !patch.boost_param.is_finite()
            || !patch.action_energy_delta.is_finite()
        {
            return Err("Invalid native player-update patch values".into());
        }
        initial += patch.initial_skill_delta as f32;
        passive += patch.passive_skill_delta as f32;
        luck = luck
            .checked_add(patch.luck_delta)
            .ok_or("Native player-update luck overflow")?;
        action_energy += patch.action_energy_delta;
    }
    for (key, v) in [
        ("action_skill_init", initial),
        ("action_skill", passive),
        ("action_energy", action_energy),
        (
            "action_viol",
            *d.weather_violation.get(weather).unwrap_or(&0.),
        ),
        ("luck_bonus", luck as f32),
        (
            "weak_skill",
            if luck == 0 && energy <= d.weak_skill {
                1.
            } else {
                0.
            },
        ),
    ] {
        if !v.is_finite() {
            return Err("Invalid native player-update result".into());
        }
        next.put(key, number(v))?;
    }
    let empty = match next.required("class_exp")? {
        Value::Null => true,
        Value::Vector(v) => v.is_empty(),
        Value::Object(v) | Value::Table(v) => v.is_empty(),
        _ => false,
    };
    if empty {
        next.put("class_exp", Value::Vector(vec![0.; d.class_exp_length]))?;
    }
    for (key, max) in [("skill", 5.), ("skill2", 1.)] {
        let Value::Object(v) = next.member_mut(key).unwrap() else {
            return Err("Expected mutable native skill fields".into());
        };
        for (_, v) in v {
            *v = number(v.number()?.clamp(0., max));
        }
    }
    *runtime = next;
    Ok(())
}
/// skill2.update_gk's exact first-patch removal and unchanged-zone fast path.
/// Returns false only when native code skips update_man for an existing bonus.
pub fn update_goalkeeper(
    runtime: &mut Value,
    weather: &str,
    gf: f32,
    red_cards: u32,
    patches: &mut Vec<crate::match_attributes::Patch>,
) -> Result<bool> {
    let model = attribute_model(runtime, red_cards)?;
    let [x, y] = model.position;
    let own = if model.team == 0 { 0 } else { 11 };
    let inner = if model.team == 0 { 1 } else { 10 };
    let zone = model.goalkeeper && ((x == own && y == 3) || (x == inner && (2..=4).contains(&y)));
    let first = patches.iter().position(|p| p.id == "class_bonus_gk");
    if zone && first.is_some() {
        return Ok(false);
    }
    let mut next = runtime.clone();
    let mut next_patches = patches.clone();
    if let Some(i) = first {
        next_patches.remove(i);
    }
    if zone {
        if let Some(patch) = model.goalkeeper_patch() {
            next_patches.push(patch);
        }
    }
    update_physics(&mut next, weather, gf, red_cards, &next_patches)?;
    *runtime = next;
    *patches = next_patches;
    Ok(true)
}
/// load_man_motivation runs only for newly created field objects. Existing
/// players retain their motivation fields during load_replace.
pub fn load_motivation(
    runtime: &mut Value,
    campaign: &Value,
    team: &Value,
    global_hard: bool,
) -> Result<()> {
    let mut next = runtime.clone();
    if let Some(v) = campaign.member("training_position") {
        next.put("spec_bonus", v.clone())?;
    }
    if let Some(m) = team.member("motivation") {
        let id = m
            .required("id")?
            .text()
            .ok_or("Invalid native motivation ID")?;
        if ["relax", "important"].contains(&id) {
            let level = m.required("level")?.number()?;
            if level.fract() != 0. || level < 0. {
                return Err("Invalid native motivation level".into());
            }
            let d = definitions();
            let values = if id == "relax" {
                &d.relax_energy
            } else {
                &d.important_duration
            };
            let bonus = *values
                .get(level as usize)
                .ok_or("Unknown native motivation level")?;
            if id == "relax" {
                next.put("energy_bonus", number(bonus))?;
                next.put("luck_factor", number(0.))?;
                next.put(
                    "potential_bonus",
                    number(-if global_hard {
                        d.relax_potential_hard
                    } else {
                        d.relax_potential
                    }),
                )?;
            } else {
                next.put("luck_dur_bonus", number(bonus))?;
            }
        }
    }
    *runtime = next;
    Ok(())
}
fn number(v: f32) -> Value {
    Value::Number(v as f64)
}
fn fields(v: &Value) -> Result<&[(String, Value)]> {
    match v {
        Value::Object(v) | Value::Table(v) => Ok(v),
        _ => Err("Expected native player table".into()),
    }
}
fn optional_number(v: &Value, key: &str) -> Result<f32> {
    match v.member(key) {
        None | Some(Value::Null) => Ok(0.),
        Some(v) => v.number(),
    }
}
fn enabled(v: &Value, key: &str) -> bool {
    v.member(key).is_some_and(Value::truthy)
}
fn empty_parameters(rows: &[[String; 2]]) -> Value {
    Value::Object(rows.iter().map(|v| (v[1].clone(), number(0.))).collect())
}
fn skill_target(id: &str) -> Result<(&'static str, &'static str)> {
    let d = definitions();
    for (kind, rows) in [("skill", &d.skills), ("talent", &d.talents)] {
        if let Some(row) = rows.iter().find(|row| row[0] == id) {
            return Ok((kind, &row[1]));
        }
    }
    Err(format!("Unknown native field-player skill {id}"))
}
fn nation_skill<'a>(
    nation: Option<&'a Value>,
    class: &str,
    class_star: f32,
) -> Result<Option<&'a str>> {
    let Some(skill) = nation
        .and_then(|v| v.member("skill"))
        .filter(|v| v.truthy())
    else {
        return Ok(None);
    };
    let skill = skill.text().ok_or("Invalid native nationality skill")?;
    if class_star > 0.
        && class == "gk"
        && ["skill_kick_forward", "skill_avoid_trick"].contains(&skill)
    {
        return Ok(None);
    }
    Ok(Some(skill))
}
/// Atomic base refresh for both existing players and newly created substitutes.
/// Unassigned fields (patches, counters, maxed_exp below its threshold, existing
/// nation flags) deliberately retain native create_man/reused-object semantics.
/// This build's show_fake_params unconditionally returns zero, so fake_param is
/// cleared even when the campaign contains param_f/genius_f/level_f members.
pub fn load_parameters(
    runtime: &mut Value,
    campaign: &Value,
    stat: Option<&Value>,
    options: Parameters<'_>,
) -> Result<()> {
    if !options.genius_factor.is_finite() || options.genius_factor <= 0. {
        return Err("Invalid native incoming-player genius factor".into());
    }
    let d = definitions();
    let mut next = runtime.clone();
    for key in ["guide_id", "load_name"] {
        if let Some(v) = campaign.member(key) {
            next.put(key, v.clone())?;
        }
    }
    for key in ["level", "genius", "look", "nation", "energy"] {
        next.put(key, campaign.required(key)?.clone())?;
    }
    next.put("genius_f", campaign.required("genius")?.clone())?;
    next.put(
        "number",
        campaign.member("number").cloned().unwrap_or(Value::Null),
    )?;
    let card = stat.map_or(0., |s| {
        if enabled(s, "card2") {
            2.
        } else if enabled(s, "card1") {
            1.
        } else {
            0.
        }
    });
    next.put("card", number(card))?;
    next.put(
        "trauma",
        number(if campaign.member("trauma").is_some() {
            1.
        } else {
            0.
        }),
    )?;
    let attributes = Value::Object(
        d.attributes
            .iter()
            .enumerate()
            .map(|(i, name)| Ok((name.clone(), number(campaign.attribute(i)? / 100_f32))))
            .collect::<Result<Vec<_>>>()?,
    );
    let mut base = Value::Object(vec![
        ("param".into(), attributes),
        ("skill".into(), empty_parameters(&d.skills)),
        ("talent".into(), empty_parameters(&d.talents)),
        ("skill2".into(), Value::Object(vec![])),
        ("skill_info".into(), Value::Object(vec![])),
    ]);
    let slots = fields(campaign.required("skill")?)?;
    if slots.len() < 2 {
        return Err("Missing native incoming-player skill slot".into());
    }
    let mut info = vec![];
    for (_, slot) in slots.iter().take(2) {
        if !matches!(slot, Value::Object(_) | Value::Table(_)) {
            continue;
        }
        let level = slot.required("level")?.number()?;
        if level <= 0. {
            continue;
        }
        let id = slot
            .required("id")?
            .text()
            .ok_or("Invalid native incoming-player skill ID")?;
        let (kind, short) = skill_target(id)?;
        base.member_mut(kind).unwrap().put(short, number(level))?;
        // appendValue preserves slot order and duplicate skill-info keys.
        info.push((id.to_string(), slot.clone()));
    }
    base.put("skill_info", Value::Object(info))?;
    let basic = campaign.basic_class()?;
    base.put(
        "skill2",
        Value::Object(
            d.classes
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, c)| (c.0.clone(), number(if i == basic { 1. } else { 0. })))
                .collect(),
        ),
    )?;
    let star = optional_number(campaign, "class_star")?;
    let class = campaign
        .selected_class()?
        .unwrap_or_else(|| d.classes[basic].0.clone());
    if !d.classes.iter().any(|c| c.0 == class) {
        return Err("Unknown native incoming-player class".into());
    }
    if let Some(classes) = campaign.member("class2") {
        if star - fields(classes)?.len() as f32 >= d.max_special - 4. {
            next.put("maxed_exp", classes.clone())?;
        }
    }
    next.put("class", Value::Text(class.clone()))?;
    next.put("class_star", number(star))?;
    let tree = campaign.required("tree")?;
    next.put("tree", tree.clone())?;
    let nation = nation_skill(options.nation_definition, &class, star)?;
    let gf = options.genius_factor;
    let mut potential = d.genius_start + campaign.required("genius")?.number()? * gf;
    if enabled(tree, "talent_bonus") {
        potential += gf;
    }
    if let Some(id) = nation {
        let (kind, short) = skill_target(id)?;
        if enabled(base.required(kind)?, short) {
            potential += gf;
        }
    }
    if !potential.is_finite() {
        return Err("Invalid native incoming-player potential".into());
    }
    next.put("potential", number(potential))?;
    next.put("base", base)?;
    if !options.license_game {
        let nation_flags = next
            .member_mut("nation_skill")
            .ok_or("Missing native runtime nationality flags")?;
        if let Some(id) = nation {
            nation_flags.put("skill", Value::Text(id.into()))?;
        }
        if let Some(def) = options.nation_definition {
            if def.member("special").is_some()
                && d.classes.iter().any(|c| c.0 == class && c.1.is_some())
            {
                nation_flags.put("special", number(1.))?;
            }
            if def.member("universal").is_some()
                && star > 1.
                && ["df", "mf", "fw"].contains(&class.as_str())
            {
                nation_flags.put("universal", number(1.))?;
            }
            for key in [
                "pressing",
                "nice_pass",
                "nice_lofted_pass",
                "control",
                "capture",
                "strong_flank",
            ] {
                if def.member(key).is_some() {
                    nation_flags.put(key, number(1.))?;
                }
            }
        }
    }
    next.put("fake_param", Value::Null)?;
    *runtime = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn campaign_capture_does_not_traverse_transfer_ownership_cycles() {
        use super::*;
        let mut decoded = vec![];
        let value = capture_campaign_player_fields(
            vec![("id".into(), 7), ("loan".into(), -1), ("to_purchase".into(), -2), ("energy".into(), 83)],
            |v| {
                assert_ne!(v, -1, "loan ownership graph must not be traversed");
                assert_ne!(v, -2, "pending purchase ownership graph must not be traversed");
                decoded.push(v);
                Ok(Value::Number(v as f64))
            },
        )
        .unwrap();
        assert_eq!(decoded, vec![7, 83]);
        assert!(value.member("loan").is_none());
        assert!(value.member("advisor_loan").is_some_and(Value::truthy));
        assert!(value.member("to_purchase").is_none());
        assert_eq!(value.required("energy").unwrap().number().unwrap(), 83.);
        assert_eq!(
            capture_campaign_player_fields(vec![("param".into(), 0)], |_| {
                Err("Unsupported gameplay value".into())
            })
            .unwrap_err(),
            "param: Unsupported gameplay value"
        );
    }
    #[test]
    fn live_runtime_capture_skips_changed_player_images_but_preserves_gameplay() {
        use super::*;
        // Opaque model/texture handles cannot be portable roster Values. The
        // reader must not invoke its decoder anywhere in the image subtree.
        let mut decoded = vec![];
        let fields = vec![
            ("link_id".into(), 1),
            ("image".into(), 983040),
            ("patch".into(), 1245184),
            ("card".into(), 2),
            ("class_exp".into(), 3),
        ];
        let value = capture_runtime_fields(fields, |v| {
            decoded.push(v);
            if v > 100 {
                return Err("Unsupported native roster value".into());
            }
            Ok(Value::Number(v as f64))
        })
        .unwrap();
        assert_eq!(decoded, vec![1, 2, 3]);
        assert!(value.member("image").is_none());
        assert_eq!(value.required("card").unwrap().number().unwrap(), 2.);
        assert_eq!(value.required("class_exp").unwrap().number().unwrap(), 3.);
        assert_eq!(value.required("patch").unwrap(), &Value::Object(vec![]));
        assert_eq!(
            value,
            Value::Object(vec![
                ("link_id".into(), Value::Number(1.)),
                ("patch".into(), Value::Object(vec![])),
                ("card".into(), Value::Number(2.)),
                ("class_exp".into(), Value::Number(3.)),
            ])
        );
    }
    #[test]
    fn live_runtime_capture_does_not_hide_unknown_gameplay_values() {
        use super::*;
        let error = capture_runtime_fields(vec![("param".into(), 983040)], |_| {
            Err("Unsupported native roster value".into())
        })
        .unwrap_err();
        assert_eq!(error, "param: Unsupported native roster value");
    }
    use super::*;
    fn obj(rows: Vec<(&str, Value)>) -> Value {
        Value::Object(rows.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
    fn skill(id: &str, rank: f32) -> Value {
        obj(vec![
            ("id", Value::Text(id.into())),
            ("level", number(rank)),
        ])
    }
    fn campaign() -> Value {
        obj(vec![
            ("level", number(12.)),
            ("genius", number(2.)),
            ("look", Value::Vector(vec![1., 2.])),
            ("nation", Value::Text("PL".into())),
            ("energy", number(74.)),
            ("class", number(3.)),
            ("class_star", number(2.)),
            ("param", Value::Vector(vec![73., 1., 24., 6.])),
            ("tree", obj(vec![("talent_bonus", number(1.))])),
            ("class2", obj(vec![("a", Value::Text("cf".into()))])),
            (
                "skill",
                obj(vec![
                    ("", skill("skill_head_play", 1.)),
                    ("", skill("skill_head_play", 3.)),
                    ("", skill("skill_cannon_kick", 3.)),
                ]),
            ),
        ])
    }
    fn runtime() -> Value {
        obj(vec![
            ("nation_skill", obj(vec![])),
            ("base", obj(vec![("predecessor", number(99.))])),
            ("maxed_exp", Value::Null),
            ("fake_param", obj(vec![("old", number(1.))])),
        ])
    }
    fn active(class: &str, slots: [Value; 2], nation: Option<&Value>, pos: [f32; 2]) -> Value {
        let mut p = campaign();
        p.put("class2", obj(vec![("a", Value::Text(class.into()))]))
            .unwrap();
        p.put("skill", obj(slots.into_iter().map(|s| ("", s)).collect()))
            .unwrap();
        let mut r = create(4, 0).unwrap();
        r.put("p", Value::Vector(pos.to_vec())).unwrap();
        load(&mut r, &p, nation, false).unwrap();
        r
    }
    fn scalar(r: &Value, k: &str) -> f32 {
        r.required(k).unwrap().number().unwrap()
    }
    #[test]
    fn script_catalog_distinguishes_hard_pressing_from_head_play() {
        let catalog = ability_catalog();
        assert_eq!(catalog.len(), 29);
        assert!(catalog.contains(&("skill", "hpr", "skill_hard_pressing")));
        assert!(!catalog.contains(&("skill", "hpr", "skill_head_play")));
        assert!(catalog.contains(&("talent", "head_play", "skill_head_play")));
        let unique: std::collections::BTreeSet<_> = catalog.iter().map(|(_, _, id)| id).collect();
        assert_eq!(unique.len(), 29);
    }
    #[test]
    fn runtime_weather_focus_and_patch_sequence_preserve_native_f32_order() {
        let nation = obj(vec![("special", number(1.))]);
        let mut r = active("cf", [Value::Null, Value::Null], Some(&nation), [9., 3.]);
        // load_parameters copies special for the specialist; potential14.
        r.put("energy", number(25.)).unwrap();
        r.put("potential_bonus", number(-2.)).unwrap();
        let patches = vec![crate::match_attributes::Patch {
            modeled: true,
            initial_skill_delta: 6.,
            passive_skill_delta: 6.,
            ..Default::default()
        }];
        update_physics(&mut r, "snow", 3., 0, &patches).unwrap();
        // round(14*25/100+3)=7, snow penalty4, then focus-2 and patch+6.
        assert_eq!(scalar(&r, "action_skill_init"), 3.);
        assert_eq!(scalar(&r, "action_skill"), 7.);
        assert_eq!(scalar(&r, "weak_skill"), 1.);
        assert_eq!(
            r.required("param_energy").unwrap(),
            &Value::Vector(vec![1.; 4])
        );
        assert_eq!(
            r.required("class_exp").unwrap(),
            &Value::Vector(vec![0.; 13])
        );
        r.put("energy", number(80.)).unwrap();
        update_physics(&mut r, "rain", 3., 0, &[]).unwrap();
        assert_eq!(scalar(&r, "action_viol"), 15.);
        assert_eq!(scalar(&r, "action_energy"), 0.);
        // update_man's param_energy.clear removes the previous tired flags.
        assert_eq!(
            r.required("param_energy").unwrap(),
            &Value::Vector(vec![0.; 4])
        );
        update_physics(&mut r, "hot", 3., 0, &[]).unwrap();
        assert_eq!(scalar(&r, "action_energy"), 3.);
    }
    #[test]
    fn runtime_patch_boost_clamp_and_anger_energy_weakness_are_rebuilt() {
        let mut r = active("fw", [Value::Null, Value::Null], None, [8., 3.]);
        r.put("energy", number(0.)).unwrap();
        let patches = vec![crate::match_attributes::Patch {
            modeled: true,
            attribute_delta: [20., 0., -100., 0.],
            boost_param: 0.5,
            luck_delta: 1,
            action_energy_delta: 2.,
            ..Default::default()
        }];
        update_physics(&mut r, "hot", 3., 0, &patches).unwrap();
        let p = r.required("param").unwrap();
        assert_eq!(scalar(p, "prec"), (0.2f32 * 1.5));
        assert_eq!(scalar(p, "atak"), 0.01);
        assert_eq!(scalar(&r, "luck_bonus"), 1.);
        assert_eq!(scalar(&r, "weak_skill"), 0.);
        assert_eq!(scalar(&r, "action_energy"), 5.);
        let before = r.clone();
        let bad = vec![crate::match_attributes::Patch {
            modeled: false,
            ..Default::default()
        }];
        assert!(update_physics(&mut r, "normal", 3., 0, &bad).is_err());
        assert_eq!(r, before);
        update_physics(&mut r, "normal", 3., 0, &[]).unwrap();
        assert_eq!(scalar(&r, "luck_bonus"), 0.);
        assert_eq!(scalar(&r, "weak_skill"), 1.);
        assert_eq!(scalar(&r, "action_energy"), 0.);
    }
    #[test]
    fn goalkeeper_update_preserves_existing_bonus_and_removes_only_first_match() {
        let mut r = active("gk", [Value::Null, Value::Null], None, [0., 3.]);
        r.put("role", Value::Text("gk".into())).unwrap();
        let mut patches = vec![];
        assert!(update_goalkeeper(&mut r, "normal", 3., 0, &mut patches).unwrap());
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].id, "class_bonus_gk");
        r.put("action_energy", number(99.)).unwrap();
        assert!(!update_goalkeeper(&mut r, "hot", 3., 0, &mut patches).unwrap());
        assert_eq!(scalar(&r, "action_energy"), 99.);
        patches.push(patches[0].clone());
        r.put("p", Value::Vector(vec![2., 3.])).unwrap();
        assert!(update_goalkeeper(&mut r, "hot", 3., 0, &mut patches).unwrap());
        assert_eq!(patches.len(), 1);
        assert_eq!(scalar(&r, "action_energy"), 3.);
        assert!(update_goalkeeper(&mut r, "normal", 3., 0, &mut patches).unwrap());
        assert!(patches.is_empty());
    }
    #[test]
    fn keeper_zone_uses_role_both_sides_and_untrained_outfielder_distinction() {
        let mut r = active("df", [Value::Null, Value::Null], None, [10., 2.]);
        r.put("team", number(1.)).unwrap();
        r.put("role", Value::Text("gk".into())).unwrap();
        let mut patches = vec![];
        update_goalkeeper(&mut r, "normal", 3., 0, &mut patches).unwrap();
        assert!(patches.is_empty());
        r.put("class_star", number(0.)).unwrap();
        update_goalkeeper(&mut r, "normal", 3., 0, &mut patches).unwrap();
        assert_eq!(patches.len(), 1);
        r.put("role", Value::Text("df".into())).unwrap();
        update_goalkeeper(&mut r, "normal", 3., 0, &mut patches).unwrap();
        assert!(patches.is_empty());
    }
    #[test]
    fn fresh_native_defaults_do_not_inherit_predecessor_identity_or_status() {
        let r = create(7, 1).unwrap();
        assert_eq!(r.required("id").unwrap().number().unwrap(), 7.);
        assert_eq!(r.required("team").unwrap().number().unwrap(), 1.);
        assert_eq!(r.required("manage_id").unwrap().number().unwrap(), -1.);
        assert_eq!(r.required("max_energy").unwrap().number().unwrap(), 100.);
        assert_eq!(r.required("luck_factor").unwrap().number().unwrap(), 1.);
        assert_eq!(r.required("on").unwrap().number().unwrap(), 1.);
        for k in [
            "p",
            "p0",
            "turn_p0",
            "link_id",
            "genius_f",
            "class_exp",
            "maxed_exp",
        ] {
            assert_eq!(r.required(k).unwrap(), &Value::Null);
        }
        for k in ["skill", "talent", "patch", "nation_skill"] {
            assert!(fields(r.required(k).unwrap()).unwrap().is_empty());
        }
        assert_eq!(
            r.required("param_energy").unwrap(),
            &Value::Vector(vec![0.; 4])
        );
        assert!(create(11, 0).is_err());
        assert!(create(0, 2).is_err());
    }
    #[test]
    fn positional_reload_reflects_both_axes_without_moving_current_player() {
        let mut p = campaign();
        p.put("placement", Value::Vector(vec![1., 8.])).unwrap();
        let mut r = create(0, 0).unwrap();
        r.put("p", Value::Vector(vec![5., 4.])).unwrap();
        load_position(&mut r, &p, 0).unwrap();
        assert_eq!(r.required("p0").unwrap(), &Value::Vector(vec![8., 1.]));
        load_position(&mut r, &p, 1).unwrap();
        assert_eq!(r.required("p0").unwrap(), &Value::Vector(vec![3., 5.]));
        assert_eq!(r.required("p").unwrap(), &Value::Vector(vec![5., 4.]));
        assert_eq!(r.required("turn_p0").unwrap(), &Value::Null);
    }
    #[test]
    fn centre_forward_national_grant_and_class_bonus_keep_duplicate_info_entries() {
        let nation = obj(vec![("skill", Value::Text("skill_head_play".into()))]);
        let mut r = active("cf", [Value::Null, Value::Null], Some(&nation), [9., 3.]);
        rebuild_abilities(&mut r).unwrap();
        assert_eq!(
            r.required("talent")
                .unwrap()
                .required("head_play")
                .unwrap()
                .number()
                .unwrap(),
            2.
        );
        let info = fields(r.required("skill_info").unwrap()).unwrap();
        assert_eq!(info.len(), 2);
        assert_eq!(info[0].0, "skill_head_play");
        assert_eq!(info[1].0, "skill_head_play");
        assert!(enabled(&info[0].1, "bonus"));
        assert!(enabled(&info[1].1, "class_bonus"));
        let once = r.clone();
        rebuild_abilities(&mut r).unwrap();
        assert_eq!(r, once);
        r.put("p", Value::Vector(vec![6., 3.])).unwrap();
        rebuild_abilities(&mut r).unwrap();
        assert_eq!(
            r.required("talent")
                .unwrap()
                .required("head_play")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
    }
    #[test]
    fn defensive_midfielder_replaces_national_info_but_increments_learned_info() {
        let nation = obj(vec![("skill", Value::Text("skill_intercept".into()))]);
        let mut r = active("dm", [Value::Null, Value::Null], Some(&nation), [3., 3.]);
        rebuild_abilities(&mut r).unwrap();
        let info = fields(r.required("skill_info").unwrap()).unwrap();
        assert_eq!(info.len(), 1);
        assert_eq!(info[0].1, bonus_info("skill_intercept", 2., None));
        assert_eq!(
            r.required("talent")
                .unwrap()
                .required("intercept")
                .unwrap()
                .number()
                .unwrap(),
            2.
        );
        let mut learned = active(
            "dm",
            [skill("skill_intercept", 3.), Value::Null],
            Some(&nation),
            [3., 3.],
        );
        rebuild_abilities(&mut learned).unwrap();
        assert_eq!(
            learned
                .required("talent")
                .unwrap()
                .required("intercept")
                .unwrap()
                .number()
                .unwrap(),
            4.
        );
        let info = fields(learned.required("skill_info").unwrap()).unwrap();
        assert_eq!(info.len(), 1);
        assert_eq!(info[0].1, skill("skill_intercept", 4.));
        assert_eq!(
            learned.required("potential").unwrap().number().unwrap(),
            17.
        );
    }
    #[test]
    fn ability_rebuild_retains_no_predecessor_ranks_and_rolls_back_late_bad_info() {
        let nation = obj(vec![("skill", Value::Text("skill_far_pass".into()))]);
        let mut r = active(
            "cf",
            [skill("skill_head_play", 3.), Value::Null],
            Some(&nation),
            [9., 3.],
        );
        r.put("skill", obj(vec![("cnk", number(5.))])).unwrap();
        rebuild_abilities(&mut r).unwrap();
        assert_eq!(
            r.required("skill")
                .unwrap()
                .required("cnk")
                .unwrap()
                .number()
                .unwrap(),
            0.
        );
        assert_eq!(
            r.required("skill")
                .unwrap()
                .required("fps")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
        r.member_mut("base")
            .unwrap()
            .put("skill_info", obj(vec![]))
            .unwrap();
        let before = r.clone();
        assert!(rebuild_abilities(&mut r).is_err());
        assert_eq!(r, before);
    }
    fn load(r: &mut Value, p: &Value, n: Option<&Value>, license: bool) -> Result<()> {
        load_parameters(
            r,
            p,
            None,
            Parameters {
                genius_factor: 3.,
                nation_definition: n,
                license_game: license,
            },
        )
    }
    #[test]
    fn incoming_base_is_rebuilt_with_native_f32_and_first_two_slot_assignment() {
        let mut r = runtime();
        load(&mut r, &campaign(), None, false).unwrap();
        let b = r.required("base").unwrap();
        assert!(b.member("predecessor").is_none());
        assert_eq!(
            b.required("param")
                .unwrap()
                .required("prec")
                .unwrap()
                .number()
                .unwrap()
                .to_bits(),
            (73f32 / 100.).to_bits()
        );
        assert_eq!(
            b.required("talent")
                .unwrap()
                .required("head_play")
                .unwrap()
                .number()
                .unwrap(),
            3.
        );
        assert_eq!(
            b.required("skill")
                .unwrap()
                .required("cnk")
                .unwrap()
                .number()
                .unwrap(),
            0.
        );
        assert_eq!(fields(b.required("skill_info").unwrap()).unwrap().len(), 2);
        assert_eq!(r.required("potential").unwrap().number().unwrap(), 14.);
        assert_eq!(r.required("class").unwrap().text(), Some("cf"));
        assert_eq!(
            b.required("skill2")
                .unwrap()
                .required("fw")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
        assert_eq!(r.required("fake_param").unwrap(), &Value::Null);
    }
    #[test]
    fn nationality_duplicate_adds_potential_and_flags_use_presence_even_inactive_values() {
        let def = obj(vec![
            ("skill", Value::Text("skill_head_play".into())),
            ("special", Value::Null),
            ("pressing", number(0.)),
            ("universal", Value::Null),
        ]);
        let mut r = runtime();
        load(&mut r, &campaign(), Some(&def), false).unwrap();
        assert_eq!(r.required("potential").unwrap().number().unwrap(), 17.);
        let n = r.required("nation_skill").unwrap();
        assert!(enabled(n, "special"));
        assert!(enabled(n, "pressing"));
        assert!(!enabled(n, "universal"));
        let mut universal = campaign();
        universal
            .put("class2", obj(vec![("a", Value::Text("fw".into()))]))
            .unwrap();
        load(&mut r, &universal, Some(&def), false).unwrap();
        assert!(enabled(r.required("nation_skill").unwrap(), "universal"));
        // Reloading an existing native object does not clear old nation flags.
        assert!(enabled(r.required("nation_skill").unwrap(), "special"));
        let mut license = runtime();
        load(&mut license, &campaign(), Some(&def), true).unwrap();
        assert_eq!(
            license.required("potential").unwrap().number().unwrap(),
            17.
        );
        assert!(fields(license.required("nation_skill").unwrap())
            .unwrap()
            .is_empty());
    }
    #[test]
    fn goalkeeper_nationality_exclusion_depends_on_training_tier() {
        let def = obj(vec![("skill", Value::Text("skill_avoid_trick".into()))]);
        let mut p = campaign();
        p.put("class", number(0.)).unwrap();
        p.put("class2", obj(vec![("a", Value::Text("gk".into()))]))
            .unwrap();
        p.put(
            "skill",
            obj(vec![
                ("", skill("skill_avoid_trick", 2.)),
                ("", Value::Null),
            ]),
        )
        .unwrap();
        let mut r = runtime();
        load(&mut r, &p, Some(&def), false).unwrap();
        assert_eq!(r.required("potential").unwrap().number().unwrap(), 14.);
        assert!(r
            .required("nation_skill")
            .unwrap()
            .member("skill")
            .is_none());
        p.put("class_star", number(0.)).unwrap();
        load(&mut r, &p, Some(&def), false).unwrap();
        assert_eq!(r.required("potential").unwrap().number().unwrap(), 17.);
    }
    #[test]
    fn trauma_presence_stat_card_precedence_fake_params_and_conditional_maxed_state() {
        let mut p = campaign();
        p.put("trauma", Value::Null).unwrap();
        p.put("genius_f", number(5.)).unwrap();
        p.put("param_f", Value::Vector(vec![999.; 4])).unwrap();
        p.put("class_star", number(18.)).unwrap();
        let stat = obj(vec![("card1", number(1.)), ("card2", number(1.))]);
        let mut r = runtime();
        load_parameters(
            &mut r,
            &p,
            Some(&stat),
            Parameters {
                genius_factor: 3.,
                nation_definition: None,
                license_game: false,
            },
        )
        .unwrap();
        assert_eq!(r.required("card").unwrap().number().unwrap(), 2.);
        assert!(enabled(&r, "trauma"));
        assert_eq!(r.required("genius_f").unwrap().number().unwrap(), 2.);
        assert_eq!(
            r.required("maxed_exp").unwrap(),
            p.required("class2").unwrap()
        );
        assert_eq!(r.required("fake_param").unwrap(), &Value::Null);
        p.put("class_star", number(2.)).unwrap();
        load(&mut r, &p, None, false).unwrap();
        assert_eq!(
            r.required("maxed_exp").unwrap(),
            p.required("class2").unwrap()
        );
    }
    #[test]
    fn late_invalid_skill_rolls_back_all_metadata_writes() {
        let mut p = campaign();
        p.put(
            "skill",
            obj(vec![("", skill("skill_unknown", 1.)), ("", Value::Null)]),
        )
        .unwrap();
        let mut r = runtime();
        let before = r.clone();
        assert!(load(&mut r, &p, None, false).is_err());
        assert_eq!(r, before);
    }
    #[test]
    fn fresh_player_motivation_preserves_native_independent_effects_and_level_index() {
        let mut p = campaign();
        p.put("training_position", number(2.)).unwrap();
        let mut r = runtime();
        let team = |id: &str, level: f32| {
            obj(vec![(
                "motivation",
                obj(vec![
                    ("id", Value::Text(id.into())),
                    ("level", number(level)),
                ]),
            )])
        };
        load_motivation(&mut r, &p, &obj(vec![]), false).unwrap();
        assert_eq!(r.required("spec_bonus").unwrap().number().unwrap(), 2.);
        assert!(r.member("energy_bonus").is_none());
        load_motivation(&mut r, &p, &team("relax", 2.), true).unwrap();
        assert_eq!(r.required("energy_bonus").unwrap().number().unwrap(), 6.);
        assert_eq!(
            r.required("potential_bonus").unwrap().number().unwrap(),
            -2.
        );
        assert_eq!(r.required("luck_factor").unwrap().number().unwrap(), 0.);
        load_motivation(&mut r, &p, &team("important", 1.), false).unwrap();
        assert_eq!(r.required("luck_dur_bonus").unwrap().number().unwrap(), 2.);
        assert_eq!(r.required("energy_bonus").unwrap().number().unwrap(), 6.);
        load_motivation(&mut r, &p, &team("relax", 0.), false).unwrap();
        assert_eq!(
            r.required("potential_bonus").unwrap().number().unwrap(),
            -1.
        );
        let before = r.clone();
        assert!(load_motivation(&mut r, &p, &team("relax", 3.), false).is_err());
        assert_eq!(r, before);
    }
}
