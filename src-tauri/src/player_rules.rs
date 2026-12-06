//! Atomic player edits derived from the installed game's class and perk rules.
use crate::{
    development::Tree,
    editor::{Session, CLASSES},
    format::{self, Result, Save, Value},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Serialize, Clone, Debug)]
pub struct Health {
    pub injured: bool,
    pub recovery_days: f32,
    pub treatment: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct HealthEdit {
    pub recovery_days: f32,
}
#[derive(Serialize, Clone, Debug)]
pub struct Market {
    pub interest: Option<f32>,
    pub exclusive: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleAction {
    Train {
        slot: usize,
        skill: String,
    },
    Class {
        code: String,
        #[serde(default)]
        grant_xp: bool,
    },
    Learn {
        node: String,
        #[serde(default)]
        grant_xp: bool,
    },
    Rates {
        experience: u8,
        talent: u8,
        matches: u32,
    },
}
#[derive(Serialize, Clone, Debug)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub group: String,
    pub learned: bool,
    pub enabled: bool,
    pub reason: String,
    pub parents: Vec<String>,
}
#[derive(Serialize, Clone, Debug)]
pub struct Progression {
    pub ranks: BTreeMap<String, f32>,
    pub nodes: Vec<Node>,
    pub class_choices: Vec<String>,
    pub next_xp: f32,
    pub max_points: u32,
    pub xp_available: f32,
    pub warning: Option<String>,
}
const XP: [f32; 21] = [
    70., 120., 170., 220., 290., 360., 440., 520., 600., 690., 790., 910., 1040., 1170., 1300.,
    1430., 1560., 1700., 1850., 1900., 2100.,
];
const POS: [&str; 13] = [
    "GK", "SW", "CD", "LD", "RD", "DM", "CM", "AM", "LM", "RM", "CF", "LF", "RF",
];
const NODES: [(&str, &str, &str, &str, u8, &[&str]); 16] = [
    (
        "favorite1",
        "Team-of-round Glory",
        "Fans",
        "favorite",
        1,
        &[],
    ),
    (
        "sponsor1",
        "Sponsor conditions +5%",
        "Fans",
        "sponsor",
        1,
        &[],
    ),
    (
        "cost1",
        "Transfer value +60%",
        "Fans",
        "cost",
        1,
        &["favorite1", "sponsor1"],
    ),
    (
        "cost2",
        "Transfer value +130%",
        "Fans",
        "cost",
        2,
        &["cost1"],
    ),
    (
        "experience1",
        "Experience +30%",
        "Dedication",
        "experience",
        1,
        &[],
    ),
    (
        "experience2",
        "Experience +70%",
        "Dedication",
        "experience",
        2,
        &["experience1"],
    ),
    ("param1", "Focus +2 points", "Dedication", "param", 1, &[]),
    (
        "param2",
        "Focus +3 points",
        "Dedication",
        "param",
        2,
        &["param1", "experience2"],
    ),
    ("talent1", "Talent training I", "Talent", "talent", 1, &[]),
    (
        "talent2",
        "Talent training II",
        "Talent",
        "talent",
        2,
        &["talent1"],
    ),
    (
        "talent_length1",
        "Training time −30%",
        "Talent",
        "talent_length",
        1,
        &["talent1"],
    ),
    (
        "talent_length2",
        "Training time −70%",
        "Talent",
        "talent_length",
        2,
        &["talent_length1", "talent2"],
    ),
    (
        "stamina_half",
        "Half-time recovery",
        "Stamina",
        "stamina_half",
        1,
        &[],
    ),
    (
        "stamina_absent",
        "Reserve recovery",
        "Stamina",
        "stamina_absent",
        1,
        &[],
    ),
    (
        "stamina_trauma",
        "Injury risk −20%",
        "Stamina",
        "trauma",
        1,
        &["stamina_half"],
    ),
    (
        "stamina_card",
        "Card risk −30%",
        "Stamina",
        "card",
        1,
        &["stamina_trauma"],
    ),
];
fn num(s: &Save, id: u32, k: &str) -> Option<f32> {
    s.field(id, k).and_then(|i| s.number(i)).ok()
}
fn classes(s: &Save, id: u32) -> Vec<String> {
    s.field(id, "class2")
        .ok()
        .and_then(|i| {
            if let Ok(Value::Map(ids, _)) = s.value(i) {
                Some(
                    ids.iter()
                        .filter_map(|i| s.string(*i).ok())
                        .map(|x| x.to_uppercase())
                        .collect(),
                )
            } else {
                None
            }
        })
        .unwrap_or_default()
}
pub fn health(s: &Save, id: u32) -> Health {
    Health {
        injured: num(s, id, "trauma").unwrap_or(0.) > 0.,
        recovery_days: num(s, id, "trauma_recover").unwrap_or(0.),
        treatment: s.field(id, "trauma_support").is_ok(),
    }
}
pub fn market(s: &Save, id: u32) -> Market {
    Market {
        interest: Some(num(s, id, "value").unwrap_or(0.)),
        exclusive: num(s, id, "exclusive").unwrap_or(0.) > 0.,
    }
}
fn category(code: &str) -> usize {
    match code {
        "GK" => 0,
        "DF" | "CD" | "RD" | "LD" | "SW" => 1,
        "MF" | "CM" | "RM" | "LM" | "DM" | "AM" => 2,
        _ => 3,
    }
}
fn neighbours(code: &str) -> &'static [&'static str] {
    match code {
        "SW" => &["CD", "RD", "LD", "DM"],
        "CD" => &["RD", "LD", "SW", "DM", "CM"],
        "RD" => &["CD", "RM", "SW", "LD", "DM", "CM"],
        "LD" => &["CD", "LM", "SW", "RD", "DM", "CM"],
        "DM" => &["CM", "LM", "RM", "CD", "RD", "LD"],
        "CM" => &["RM", "LM", "AM", "DM", "LD", "RD"],
        "RM" => &["CM", "AM", "DM", "RD", "RF", "LM"],
        "LM" => &["CM", "AM", "DM", "LD", "LF", "RM"],
        "AM" => &["CM", "LM", "RM", "CF", "RF", "LF"],
        "CF" => &["RF", "LF", "AM", "CM", "LM", "RM"],
        "RF" => &["CF", "RM", "AM", "CM", "LF"],
        "LF" => &["CF", "LM", "AM", "CM", "RF"],
        _ => &[],
    }
}
fn class_choices(s: &Save, id: u32, star: u32, extra: &[String]) -> Vec<String> {
    let base = num(s, id, "class").unwrap_or(0.) as usize;
    let family = category(CLASSES.get(base).copied().unwrap_or("GK"));
    if star == 0 {
        return vec!["G".into(), "D".into(), "M".into(), "F".into()];
    }
    if star == 1 {
        return match family {
            0 => vec!["GK"],
            1 => vec!["DF", "SW", "LD", "CD", "RD", "DM"],
            2 => vec!["MF", "DM", "LM", "CM", "RM", "AM"],
            _ => vec!["FW", "LF", "CF", "RF"],
        }
        .into_iter()
        .map(str::to_string)
        .collect();
    }
    if extra.is_empty() || extra.len() >= 4 {
        return vec![];
    }
    let mut out = vec![];
    for c in extra {
        for next in neighbours(c) {
            if !extra.iter().any(|c| c == next) && !out.iter().any(|c| c == next) {
                out.push((*next).to_string());
            }
        }
    }
    out
}
fn rank(r: &BTreeMap<String, f32>, k: &str) -> f32 {
    r.get(k).copied().unwrap_or(0.)
}
fn is_learned(r: &BTreeMap<String, f32>, node: &str) -> bool {
    NODES
        .iter()
        .find(|n| n.0 == node)
        .is_some_and(|n| rank(r, n.3) >= f32::from(n.4))
}
pub fn progression(s: &Save, id: u32) -> Option<Progression> {
    let tree = Tree::read(s, id).ok()?;
    let ranks = tree.numbers();
    let star = num(s, id, "class_star")? as u32;
    let extra = classes(s, id);
    let max_points = if extra.is_empty() { 18 } else { 21 };
    let nodes = NODES
        .iter()
        .map(|(id, label, group, _key, _target, parents)| {
            let learned = is_learned(&ranks, id);
            let reason = if learned {
                "Already learned".into()
            } else if star < 2 {
                "Earn a tier 2 class first".into()
            } else if star >= max_points {
                "Specialization level cap reached".into()
            } else if !parents.iter().all(|p| is_learned(&ranks, p)) {
                "Learn the connected prerequisite nodes first".into()
            } else {
                String::new()
            };
            Node {
                id: (*id).into(),
                label: (*label).into(),
                group: (*group).into(),
                learned,
                enabled: !learned && reason.is_empty(),
                reason,
                parents: parents.iter().map(|p| (*p).into()).collect(),
            }
        })
        .collect();
    let xp_available = s
        .field(id, "class_exp")
        .and_then(|i| s.vector(i))
        .unwrap_or_default()
        .iter()
        .sum();
    Some(Progression {
        ranks,
        nodes,
        class_choices: if star < max_points {
            class_choices(s, id, star, &extra)
        } else {
            vec![]
        },
        next_xp: XP.get(star as usize).copied().unwrap_or(0.),
        max_points,
        xp_available,
        warning: None,
    })
}
// Copy-on-write: every edited child is appended; shared children remain untouched.
struct Tx<'a> {
    s: &'a Save,
    app: Vec<Vec<u8>>,
    maps: BTreeMap<u32, (Vec<u32>, Vec<String>)>,
}
impl<'a> Tx<'a> {
    fn new(s: &'a Save) -> Self {
        Self {
            s,
            app: vec![],
            maps: BTreeMap::new(),
        }
    }
    fn add(&mut self, b: Vec<u8>) -> u32 {
        let id = (self.s.records.len() + self.app.len()) as u32;
        self.app.push(b);
        id
    }
    fn set(&mut self, obj: u32, key: &str, b: Vec<u8>) -> Result<()> {
        let id = self.add(b);
        self.set_id(obj, key, id)
    }
    fn set_id(&mut self, obj: u32, key: &str, id: u32) -> Result<()> {
        if !self.maps.contains_key(&obj) {
            let Value::Map(ids, keys) = self.s.value(obj)? else {
                return Err("Unsupported player object".into());
            };
            self.maps.insert(obj, (ids.clone(), keys.clone()));
        }
        let (ids, keys) = self.maps.get_mut(&obj).unwrap();
        if let Some(i) = keys.iter().position(|k| k == key) {
            ids[i] = id;
        } else {
            ids.push(id);
            keys.push(key.into());
        }
        Ok(())
    }
    fn remove(&mut self, obj: u32, key: &str) -> Result<()> {
        if self.s.field(obj, key).is_err() {
            return Ok(());
        }
        if !self.maps.contains_key(&obj) {
            let Value::Map(ids, keys) = self.s.value(obj)? else {
                return Err("Unsupported player object".into());
            };
            self.maps.insert(obj, (ids.clone(), keys.clone()));
        }
        let (ids, keys) = self.maps.get_mut(&obj).unwrap();
        if let Some(i) = keys.iter().position(|k| k == key) {
            ids.remove(i);
            keys.remove(i);
        }
        Ok(())
    }
    fn finish(self, path: std::path::PathBuf) -> Result<Session> {
        let changes = self
            .maps
            .into_iter()
            .map(|(id, (ids, keys))| (id, format::map_value(&ids, &keys)))
            .collect();
        Session::from_bytes(path, self.s.rebuild(&changes, &self.app)?)
    }
}
pub fn apply_health(session: &Session, id: u32, h: &HealthEdit) -> Result<Session> {
    if !session.roster.contains(&id) {
        return Err("Health edits must target the human roster".into());
    }
    if !h.recovery_days.is_finite() || !(0. ..=270.).contains(&h.recovery_days) {
        return Err("Recovery must be 0–270 days".into());
    }
    let mut tx = Tx::new(&session.save);
    if h.recovery_days == 0. {
        for key in ["trauma", "trauma_recover", "trauma_support"] {
            tx.remove(id, key)?;
        }
    } else {
        tx.set(id, "trauma", format::number_value(1.))?;
        tx.set(id, "trauma_recover", format::number_value(h.recovery_days))?;
        if !health(&session.save, id).injured {
            tx.set(
                id,
                "energy",
                format::number_value(num(&session.save, id, "energy").unwrap_or(60.).min(60.)),
            )?;
        }
    }
    tx.finish(session.path.clone())
}
fn rebalance(old: &[f32], level: f32) -> Vec<f32> {
    let total = 20. + 3. * (level - 1.);
    let mut v = old.to_vec();
    let weights: Vec<f32> = old.iter().map(|n| if *n <= 1. { 0. } else { *n }).collect();
    while v.iter().sum::<f32>() < total {
        let i = (0..4)
            .filter(|i| v[*i] < 300.)
            .min_by(|a, b| ((v[*a] - 0.5) / weights[*a]).total_cmp(&((v[*b] - 0.5) / weights[*b])))
            .unwrap();
        v[i] += 1.;
    }
    while v.iter().sum::<f32>() > total {
        let i = (0..4)
            .filter(|i| v[*i] > 1.)
            .max_by(|a, b| v[*a].total_cmp(&v[*b]))
            .unwrap();
        v[i] -= 1.;
    }
    v
}
fn set_level(tx: &mut Tx<'_>, id: u32, level: f32, attributes: &[f32]) -> Result<()> {
    let level = level.clamp(1., 100.);
    tx.set(id, "level", format::number_value(level))?;
    tx.set(
        id,
        "param",
        format::vector_value(&rebalance(attributes, level)),
    )?;
    Ok(())
}
fn pool_indices(base: usize, code: Option<&str>) -> Vec<usize> {
    if let Some(code) = code {
        if let Some(i) = POS.iter().position(|c| *c == code) {
            return vec![i];
        }
    }
    match base {
        0 => vec![0],
        1 => vec![1, 2, 3, 4],
        2 => vec![5, 6, 7, 8, 9],
        _ => vec![10, 11, 12],
    }
}
fn spend_xp(tx: &mut Tx<'_>, id: u32, star: usize, code: Option<&str>, grant: bool) -> Result<()> {
    let cost = XP
        .get(star)
        .copied()
        .ok_or("Specialization level cap reached")?;
    spend_xp_cost(tx, id, code, grant, cost)
}
fn spend_xp_cost(
    tx: &mut Tx<'_>,
    id: u32,
    code: Option<&str>,
    grant: bool,
    cost: f32,
) -> Result<()> {
    let mut values = tx.s.field(id, "class_exp").and_then(|i| tx.s.vector(i))?;
    if values.len() != 13 {
        return Err("This specialization XP layout is unsupported".into());
    }
    let base = category(CLASSES[num(tx.s, id, "class").unwrap_or(0.) as usize]);
    let pool = pool_indices(code.map(category).unwrap_or(base), code);
    let total: f32 = pool.iter().map(|i| values[*i]).sum();
    if total + 0.001 < cost && !grant {
        return Err(format!("This upgrade needs {cost} specialization XP; this role has {total}. Enable Grant missing XP to supply and spend the difference."));
    }
    let left = (total - cost).max(0.);
    for i in pool {
        values[i] = if total > 0. {
            values[i] * left / total
        } else {
            0.
        };
    }
    tx.set(id, "class_exp", format::vector_value(&values))
}
fn update_slots(tx: &mut Tx<'_>, id: u32, star: u32, talent: f32, special: bool) -> Result<()> {
    let skill = tx.s.field(id, "skill")?;
    let Value::Map(old, keys) = tx.s.value(skill)? else {
        return Err("Unsupported talent slots".into());
    };
    let limits = if star == 0 {
        [0., 0.]
    } else if star == 1 {
        [1., 0.]
    } else if special {
        [1. + talent.clamp(0., 2.), 0.]
    } else {
        [
            if talent > 0. { 3. } else { 1. },
            if talent > 1. { 3. } else { 0. },
        ]
    };
    let mut ids = old.clone();
    for (i, slot) in old.iter().enumerate() {
        if !matches!(tx.s.value(*slot)?, Value::Map(..)) {
            ids[i] = tx.add(format::number_value(*limits.get(i).unwrap_or(&0.)));
        }
    }
    while ids.len() < 2 {
        ids.push(tx.add(format::number_value(limits[ids.len()])));
    }
    tx.set(
        id,
        "skill",
        format::map_value(
            &ids,
            &if keys.len() == 2 {
                keys.clone()
            } else {
                vec![String::new(); 2]
            },
        ),
    )
}
pub fn apply(session: &Session, id: u32, action: &RuleAction) -> Result<Session> {
    if !session.roster.contains(&id) {
        return Err("Player is not in the human squad".into());
    }
    let p = session.player(id)?;
    let s = &session.save;
    let info = p
        .progression
        .as_ref()
        .ok_or("This save has no supported specialization tree")?;
    let star = p.class_star.unwrap_or(0.) as u32;
    let mut tx = Tx::new(s);
    let mut ranks = info.ranks.clone();
    let mut extra = p
        .secondary_classes
        .iter()
        .map(|x| x.to_uppercase())
        .collect::<Vec<_>>();
    let mut point_delta = 1u32;
    let mut bonus_levels = 0.;
    let mut fan_bonus = 0u64;
    match action {
        RuleAction::Train { slot, skill } => {
            let old = p.skills.get(*slot).ok_or("Invalid talent slot")?;
            let cap = *p.skill_caps.get(*slot).unwrap_or(&0);
            if cap == 0 || *slot < p.skill_offset {
                return Err("This player's tier has not unlocked that talent slot".into());
            }
            if p.skills.iter().any(|s| s.progress.is_some()) {
                return Err(
                    "Finish the player's active talent training before starting another".into(),
                );
            }
            if p.skills
                .iter()
                .enumerate()
                .any(|(i, s)| i != *slot && s.id == *skill)
            {
                return Err("A player cannot learn the same talent twice".into());
            }
            if !old.id.is_empty() && old.id != *skill {
                return Err(
                    "An already selected talent cannot be replaced through training".into(),
                );
            }
            if old.level >= cap as f32 {
                return Err("Learn the required Talent medal before training another level".into());
            }
            let days = crate::talent_plan::training_days(
                &p.skill_plan,
                skill,
                old.level as u8,
                p.giftedness.unwrap_or(0.) as u8,
                rank(&ranks, "talent_length") as u8,
            )?;
            let mut skills = p.skills.clone();
            skills[*slot] = crate::editor::Skill {
                id: skill.clone(),
                level: old.level,
                progress: Some(vec![days, days]),
            };
            write_skills_capped(
                &mut tx,
                id,
                &skills,
                star,
                rank(&ranks, "talent"),
                !extra.is_empty(),
            )?;
            return tx.finish(session.path.clone());
        }
        RuleAction::Rates {
            experience,
            talent,
            matches,
        } => {
            let old_exp = rank(&ranks, "experience") as u8;
            let old_time = rank(&ranks, "talent_length") as u8;
            if *experience != old_exp || *talent != old_time {
                return Err("Learning-rate shortcuts are unavailable. Learn perks through the specialization tree; only the double positional XP match counter is editable here.".into());
            }
            if *matches > 1_000_000 {
                return Err("Double positional XP must last between 0 and 1000000 matches".into());
            }
            point_delta = 0;
            ranks.insert("special_bonus".into(), *matches as f32);
        }
        RuleAction::Class { code, grant_xp } => {
            let code = code.to_uppercase();
            if !info.class_choices.contains(&code) {
                return Err(
                    "That class is not available at this tier or from the learned classes".into(),
                );
            }
            let target = match code.as_str() {
                "G" => "GK",
                "D" => "DF",
                "M" => "MF",
                "F" => "FW",
                other => other,
            };
            let base = category(target);
            spend_xp(&mut tx, id, star as usize, Some(target), *grant_xp)?;
            tx.set(id, "class", format::number_value(base as f32))?;
            let variant = num(s, id, "planVariant").unwrap_or(0.) % 32.;
            tx.set(
                id,
                "planVariant",
                format::number_value(base as f32 * 32. + variant),
            )?;
            if star > 0 && !matches!(target, "GK" | "DF" | "MF" | "FW") {
                extra.push(target.into());
                let mut ids = vec![];
                for c in &extra {
                    ids.push(tx.add(format::bytes_value(2, c.to_lowercase().as_bytes())));
                }
                let keys = vec![String::new(); ids.len()];
                tx.set(id, "class2", format::map_value(&ids, &keys))?;
                if s.field(id, "class2_backup").is_ok() {
                    let backup = tx.add(format::map_value(&ids, &keys));
                    tx.set_id(id, "class2_backup", backup)?;
                }
            }
            if star == 0 && (p.class as usize != base || p.skill_plan.is_empty()) {
                // Native class_upgrade rebuilds the draw when the base/plan changes.
                // Use its deterministic repair seed so preview and final replay agree.
                let seed = (base as u32 * 32 + variant as u32)
                    .wrapping_add(p.birthday.unwrap_or(0.) as u32)
                    .max(1);
                let learned: Vec<_> = p
                    .skills
                    .iter()
                    .filter(|v| !v.id.is_empty())
                    .map(|v| v.id.clone())
                    .collect();
                let plan = crate::talent_plan::draw(seed, ["gk", "df", "mf", "fw"][base], &learned);
                let ids: Vec<_> = plan
                    .iter()
                    .map(|v| tx.add(format::number_value(v.months)))
                    .collect();
                let keys: Vec<_> = plan.iter().map(|v| v.id.clone()).collect();
                tx.set(id, "skillPlan", format::map_value(&ids, &keys))?;
            }
            if star == 1 {
                bonus_levels = 2.;
            }
            if extra.len() == 4 {
                ranks.insert("special_bonus".into(), 10.);
            }
        }
        RuleAction::Learn { node, grant_xp } => {
            let n = info
                .nodes
                .iter()
                .find(|n| n.id == *node)
                .ok_or("Unknown specialization node")?;
            if !n.enabled {
                return Err(n.reason.clone());
            }
            spend_xp(&mut tx, id, star as usize, None, *grant_xp)?;
            let (_, _, _, key, target, _) = NODES.iter().find(|n| n.0 == node).unwrap();
            ranks.insert((*key).into(), f32::from(*target));
            if node == "param2" {
                bonus_levels = 5.;
            }
            if node == "cost2" {
                fan_bonus = ((session.snapshot()?.resources.fans as f64) * 0.05)
                    .ceil()
                    .max(1.) as u64;
            }
            if node.starts_with("talent_length") {
                ranks.insert("talent_bonus".into(), 1.);
                let factors = [1., 0.7, 0.3];
                let old = rank(&info.ranks, "talent_length") as usize;
                let ratio = factors[*target as usize] / factors[old];
                let mut skills = p.skills.clone();
                for skill in &mut skills {
                    if let Some(progress) = &mut skill.progress {
                        for n in progress {
                            *n = (*n * ratio).ceil().max(1.);
                        }
                    }
                }
                write_skills_capped(
                    &mut tx,
                    id,
                    &skills,
                    star + point_delta,
                    rank(&ranks, "talent"),
                    !extra.is_empty(),
                )?;
            }
        }
    }
    let next = star + point_delta;
    if next > if extra.is_empty() { 18 } else { 21 } {
        return Err("Specialization level cap reached".into());
    }
    if ["stamina_half", "stamina_absent", "trauma", "card"]
        .iter()
        .all(|k| rank(&ranks, k) > 0.)
    {
        ranks.insert("stamina_age".into(), 1.);
    }
    let values: Vec<_> = ranks.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let tree = Tree::read(s, id)?.patch(s, &values, &mut tx.app)?;
    tx.set(id, "tree", tree)?;
    tx.set(id, "class_star", format::number_value(next as f32))?;
    if bonus_levels > 0. {
        set_level(&mut tx, id, p.level + bonus_levels, &p.attributes)?;
    }
    if !matches!(action,RuleAction::Learn{node,..} if node.starts_with("talent_length"))
        && !matches!(action, RuleAction::Rates { .. })
    {
        update_slots(&mut tx, id, next, rank(&ranks, "talent"), !extra.is_empty())?;
    }
    let mut changed = tx.finish(session.path.clone())?;
    if fan_bonus > 0 {
        let mut resources = changed.snapshot()?.resources;
        resources.fans = resources.fans.saturating_add(fan_bonus).min(10_000_000);
        let (bytes, _) = changed.edited(&crate::editor::Edits {
            resources: Some(resources),
            ..Default::default()
        })?;
        changed = Session::from_bytes(session.path.clone(), bytes)?;
    }
    Ok(changed)
}
fn write_skills_capped(
    tx: &mut Tx<'_>,
    id: u32,
    skills: &[crate::editor::Skill],
    star: u32,
    talent: f32,
    special: bool,
) -> Result<()> {
    let original = tx.s.field(id, "skill")?;
    let Value::Map(_old, keys) = tx.s.value(original)? else {
        return Err("Unsupported talents".into());
    };
    let mut ids = vec![];
    for (i, skill) in skills.iter().enumerate() {
        if skill.id.is_empty() {
            let cap = if star == 0 {
                0.
            } else if i == 0 {
                if star == 1 {
                    1.
                } else if special {
                    1. + talent.min(2.)
                } else if talent > 0. {
                    3.
                } else {
                    1.
                }
            } else if !special && talent >= 2. {
                3.
            } else {
                0.
            };
            ids.push(tx.add(format::number_value(cap)));
            continue;
        }
        let mut child = vec![
            tx.add(format::bytes_value(2, skill.id.as_bytes())),
            tx.add(format::number_value(skill.level)),
        ];
        let mut names = vec!["id".into(), "level".into()];
        if let Some(v) = &skill.progress {
            child.push(tx.add(format::vector_value(v)));
            names.push("progress".into());
        }
        ids.push(tx.add(format::map_value(&child, &names)));
    }
    tx.set(id, "skill", format::map_value(&ids, keys))
}

/// The same installed-game XP table used by the progress display.
pub fn xp_limit(level: u32) -> Option<f32> {
    let source = include_str!("../../src/game-progress.js");
    let json = source
        .split_once('=')
        .unwrap()
        .1
        .trim()
        .trim_end_matches(';');
    let table: serde_json::Value = serde_json::from_str(json).expect("bundled XP table");
    table["volumes"][level.to_string()]
        .as_f64()
        .filter(|n| *n > 0.)
        .map(|n| n as f32)
}
