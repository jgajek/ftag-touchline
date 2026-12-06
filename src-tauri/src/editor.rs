use crate::format::{self, Result, Save, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const CLASSES: [&str; 16] = [
    "GK", "DF", "MF", "FW", "CD", "RD", "LD", "SW", "CM", "RM", "LM", "DM", "AM", "CF", "RF", "LF",
];
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Resources {
    pub money: u64,
    pub glory: u64,
    pub fans: u64,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Skill {
    pub id: String,
    pub level: f32,
    pub progress: Option<Vec<f32>>,
}
fn loan_false(v:&bool)->bool {!*v}
#[derive(Serialize, Clone, Debug)]
pub struct Player {
    #[serde(skip_serializing_if="loan_false")]
    pub loan:bool,
    pub id: u32,
    pub name: String,
    pub nation: Option<String>,
    pub look: Option<String>,
    pub age: f32,
    pub birthday: Option<f32>,
    pub level: f32,
    pub giftedness: Option<f32>,
    pub class: f32,
    pub class_star: Option<f32>,
    pub class2: Option<f32>,
    pub secondary_classes: Vec<String>,
    pub energy: f32,
    pub experience: f32,
    pub number: Option<f32>,
    pub contract: Option<f32>,
    pub attributes: Vec<f32>,
    pub specialization: Option<Vec<f32>>,
    pub skills: Vec<Skill>,
    pub skill_plan: Vec<crate::talent_plan::Option>,
    pub skill_offset: usize,
    pub skill_caps: Vec<u8>,
    pub health: crate::player_rules::Health,
    pub market: crate::player_rules::Market,
    pub progression: Option<crate::player_rules::Progression>,
    pub development: Option<crate::development::Development>,
}
#[derive(Serialize, Clone)]
pub struct Manager {
    pub name: String,
    pub surname: String,
    pub country: String,
    pub level: Option<f32>,
    pub experience: Option<f32>,
    pub reputation: Option<f32>,
    pub abilities: BTreeMap<String, f32>,
}
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ManagerEdit {
    #[serde(default)]
    pub fields: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub abilities: BTreeMap<String, f32>,
}
#[derive(Serialize, Clone)]
pub struct Snapshot {
    pub path: String,
    pub file_name: String,
    pub version: u32,
    pub team: String,
    pub country: String,
    pub date: String,
    pub resources: Resources,
    pub facilities: Facilities,
    pub sponsor: Option<crate::sponsor::Sponsor>,
    pub manager: Manager,
    pub players: Vec<Player>,
    pub size: usize,
    pub record_count: usize,
}
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct PlayerEdit {
    #[serde(default)]
    pub actions: Vec<crate::player_rules::RuleAction>,
    pub health: Option<crate::player_rules::HealthEdit>,
    pub id: u32,
    #[serde(default)]
    pub fields: BTreeMap<String, serde_json::Value>,
    pub attributes: Option<Vec<f32>>,
    pub specialization: Option<Vec<f32>>,
    pub skills: Option<Vec<Skill>>,
    pub development: Option<crate::development::Development>,
}
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Edits {
    pub resources: Option<Resources>,
    pub club: Option<ClubEdit>,
    pub manager: Option<ManagerEdit>,
    #[serde(default)]
    pub league: Vec<crate::league::LeagueEdit>,
    #[serde(default)]
    pub players: Vec<PlayerEdit>,
}
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Facilities {
    pub stadium_level: Option<f32>,
    pub improvements: BTreeMap<String, f32>,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ClubEdit {
    pub name: Option<String>,
    pub stadium_level: Option<f32>,
    #[serde(default)]
    pub improvements: BTreeMap<String, f32>,
}
pub const IMPROVEMENTS: [&str; 15] = [
    "base",
    "scout_center",
    "junior_school",
    "infirmary",
    "gk",
    "df",
    "mf",
    "fw",
    "reservers",
    "deep_scout",
    "wide_scout",
    "junior_exp",
    "junior_param",
    "medic",
    "massagist",
];
#[derive(Serialize, Debug)]
pub struct WriteResult {
    pub path: String,
    pub backup: Option<String>,
    pub changes: usize,
}
pub struct Session {
    pub save: Save,
    pub path: PathBuf,
    pub fingerprint: Vec<u8>,
    pub manager: u32,
    pub team: u32,
    pub roster: Vec<u32>,
    /// Native schema provenance for records created by a planning overlay.
    /// Kept in memory only: GameData map encoding cannot carry this distinction.
    pub(crate) native_tables: BTreeSet<u32>,
}
fn io(e: std::io::Error) -> String {
    e.to_string()
}
fn hash(b: &[u8]) -> Vec<u8> {
    Sha256::digest(b).to_vec()
}
fn numeric(s: &Save, p: u32, k: &str) -> Result<f32> {
    s.number(s.field(p, k)?)
}
fn optional(s: &Save, p: u32, k: &str) -> Option<f32> {
    numeric(s, p, k).ok()
}
fn text(s: &Save, p: u32, k: &str) -> Result<String> {
    s.string(s.field(p, k)?)
}
fn array(s: &Save, id: u32) -> Result<Vec<u32>> {
    match s.value(id)? {
        Value::Map(ids, keys) if keys.iter().all(|s| s.is_empty()) => Ok(ids.clone()),
        _ => Err("Expected roster/skill array".into()),
    }
}
// Currency is a little-endian base-1000 float vector (not a scalar float).
pub fn currency(s: &Save, id: u32) -> Result<u64> {
    let v = s.vector(id)?;
    let mut sum = 0u64;
    for d in v.iter().rev() {
        if !d.is_finite() || d.fract() != 0. || *d < 0. || *d >= 1000. {
            return Err("Unsupported currency representation".into());
        }
        sum = sum
            .checked_mul(1000)
            .and_then(|n| n.checked_add(*d as u64))
            .ok_or("Currency exceeds supported range")?;
    }
    Ok(sum)
}
pub fn currency_value(mut n: u64) -> Vec<u8> {
    let mut v = vec![];
    loop {
        v.push((n % 1000) as f32);
        n /= 1000;
        if n == 0 {
            break;
        }
    }
    format::vector_value(&v)
}
impl Session {
    pub fn open(path: PathBuf) -> Result<Self> {
        let b = fs::read(&path).map_err(io)?;
        Self::from_bytes(path, b)
    }
    pub fn from_bytes(path: PathBuf, b: Vec<u8>) -> Result<Self> {
        let fingerprint = hash(&b);
        let save = Save::parse(b)?;
        let campaign = *save
            .roots
            .get("campaign")
            .ok_or("Campaign module is missing")?;
        let manager = save.field(campaign, "player")?;
        let team = save.field(manager, "team")?;
        let roster = array(&save, save.field(team, "list")?)?;
        if roster.is_empty() || roster.len() > 256 {
            return Err("Human team roster is empty or unsupported".into());
        }
        let result = Self {
            save,
            path,
            fingerprint,
            manager,
            team,
            roster,
            native_tables:BTreeSet::new(),
        };
        result.snapshot()?;
        Ok(result)
    }
    pub(crate) fn bind_native_tables(&mut self,tables:BTreeSet<u32>)->Result<()> {
        if !self.native_tables.is_empty() {return Err("Native schema provenance is already bound".into());}
        for id in &tables {
            if !matches!(self.save.value(*id)?,Value::Map(..)) {
                return Err("Native table provenance requires an overlay map record".into());
            }
        }
        if !tables.is_empty() {
            let mut hash=Sha256::new();hash.update(b"touchline.native-tables.v1\0");
            hash.update(&self.fingerprint);
            for id in &tables {hash.update(id.to_le_bytes());}
            self.fingerprint=hash.finalize().to_vec();
        }
        self.native_tables=tables;Ok(())
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        let s = &self.save;
        let resources = Resources {
            money: currency(s, s.field(self.manager, "gold")?)?,
            glory: currency(s, s.field(self.manager, "reputation")?)?,
            fans: {
                let p = s.field(self.manager, "fans")?;
                let n = numeric(s, p, "current")?;
                if !n.is_finite() || n < 0. {
                    return Err("Invalid fan count".into());
                }
                n as u64
            },
        };
        let campaign = *s.roots.get("campaign").unwrap();
        let date = (|| -> Result<String> {
            let cal = s.field(campaign, "calendar")?;
            let d = s.field(cal, "world")?;
            Ok(format!(
                "{:04}-{:02}-{:02}",
                numeric(s, d, "year")? as u32,
                numeric(s, d, "month")? as u32,
                numeric(s, d, "day")? as u32
            ))
        })()
        .unwrap_or_else(|_| "Campaign save".into());
        Ok(Snapshot {
            path: self.path.display().to_string(),
            file_name: self
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            version: s.version,
            team: text(s, self.team, "name")?.trim().into(),
            country: text(s, self.team, "country")?,
            date,
            resources,
            facilities: self.facilities(),
            sponsor: crate::sponsor::read(self),
            manager: self.manager_profile(),
            players: self
                .roster
                .iter()
                .map(|&id| self.player(id))
                .collect::<Result<_>>()?,
            size: s.bytes.len(),
            record_count: s.records.len(),
        })
    }
    pub fn player(&self, id: u32) -> Result<Player> {
        let s = &self.save;
        let mut skills = vec![];
        let mut skill_offset = 0;
        if let Ok(a) = s.field(id, "skill").and_then(|i| array(s, i)) {
            for (slot, i) in a.into_iter().enumerate() {
                if matches!(s.value(i)?, Value::Map(..)) {
                    skills.push(Skill {
                        id: text(s, i, "id")?,
                        level: numeric(s, i, "level")?,
                        progress: s.field(i, "progress").and_then(|j| s.vector(j)).ok(),
                    });
                } else {
                    if slot == 0 && s.number(i).ok() == Some(0.) {
                        skill_offset = 1;
                    }
                    skills.push(Skill {
                        id: "".into(),
                        level: 0.,
                        progress: None,
                    });
                }
            }
        }
        let skill_caps = player_skill_caps(s, id, &skills, skill_offset);
        Ok(Player {
            loan:s.field(id,"loan").is_ok(),
            health: crate::player_rules::health(s, id),
            market: crate::player_rules::market(s, id),
            progression: crate::player_rules::progression(s, id),
            skill_caps,
            skill_plan: crate::talent_plan::read(s, id),
            id,
            name: text(s, id, "name")?,
            nation: text(s, id, "nation").ok(),
            look: text(s, id, "look").ok(),
            age: numeric(s, id, "age")?,
            birthday: optional(s, id, "birthday"),
            level: numeric(s, id, "level")?,
            giftedness: optional(s, id, "genius"),
            class: numeric(s, id, "class")?,
            class2: optional(s, id, "class2"),
            secondary_classes: s
                .field(id, "class2")
                .ok()
                .and_then(|id| {
                    if let Ok(Value::Map(ids, _)) = s.value(id) {
                        Some(ids.iter().filter_map(|id| s.string(*id).ok()).collect())
                    } else {
                        None
                    }
                })
                .unwrap_or_default(),
            class_star: optional(s, id, "class_star"),
            energy: numeric(s, id, "energy")?,
            experience: numeric(s, id, "experience")?,
            number: optional(s, id, "number"),
            contract: optional(s, id, "circlesRemain"),
            attributes: s.vector(s.field(id, "param")?)?,
            specialization: s.field(id, "class_exp").and_then(|i| s.vector(i)).ok(),
            skills,
            skill_offset,
            development: crate::development::Tree::read(s, id).map(|t| t.view()).ok(),
        })
    }
    pub fn facilities(&self) -> Facilities {
        let s = &self.save;
        let stadium_level = s
            .field(self.manager, "fans")
            .ok()
            .and_then(|id| optional(s, id, "stadiumLevel"));
        let improvements = s
            .field(self.team, "trainers")
            .ok()
            .map(|id| {
                IMPROVEMENTS
                    .iter()
                    .filter_map(|k| optional(s, id, k).map(|n| (k.to_string(), n)))
                    .collect()
            })
            .unwrap_or_default();
        Facilities {
            stadium_level,
            improvements,
        }
    }
    pub fn manager_profile(&self) -> Manager {
        let s = &self.save;
        let abilities = s
            .field(self.manager, "ability")
            .ok()
            .and_then(|id| {
                if let Ok(Value::Map(ids, keys)) = s.value(id) {
                    Some(
                        keys.iter()
                            .zip(ids)
                            .filter_map(|(k, id)| s.number(*id).ok().map(|n| (k.clone(), n)))
                            .collect(),
                    )
                } else {
                    None
                }
            })
            .unwrap_or_default();
        Manager {
            name: text(s, self.manager, "name").unwrap_or_default(),
            surname: text(s, self.manager, "surname").unwrap_or_default(),
            country: text(s, self.manager, "country").unwrap_or_default(),
            level: optional(s, self.manager, "level")
                .or_else(|| optional(s, self.manager, "rep").map(|_| 0.)),
            experience: optional(s, self.manager, "experience")
                .or_else(|| optional(s, self.manager, "rep").map(|_| 0.)),
            reputation: optional(s, self.manager, "rep"),
            abilities,
        }
    }
    pub fn edited(&self, edits: &Edits) -> Result<(Vec<u8>, usize)> {
        if edits.players.iter().any(|p| !p.actions.is_empty()) {
            let mut current = Session::from_bytes(self.path.clone(), self.save.bytes.clone())?;
            let mut count = 0;
            for edit in &edits.players {
                if !self.roster.contains(&edit.id) {
                    return Err("Player is not in the human squad".into());
                }
                if edit.actions.len() > 32 {
                    return Err("Too many progression actions".into());
                }
                for action in &edit.actions {
                    current = crate::player_rules::apply(&current, edit.id, action)?;
                    count += 1;
                }
            }
            let mut plain = edits.clone();
            for p in &mut plain.players {
                p.actions.clear();
            }
            let (bytes, n) = current.edited(&plain)?;
            return Ok((bytes, n + count));
        }
        let rates_changed = edits.players.iter().any(|e| {
            e.development.as_ref().is_some_and(|d| {
                self.player(e.id).ok().and_then(|p| p.development).as_ref() != Some(d)
            })
        });
        if rates_changed {
            let mut current = Session::from_bytes(self.path.clone(), self.save.bytes.clone())?;
            for e in &edits.players {
                if let Some(d) = &e.development {
                    if !self.roster.contains(&e.id) {
                        return Err("Player is not in the human squad".into());
                    }
                    current = crate::player_rules::apply(
                        &current,
                        e.id,
                        &crate::player_rules::RuleAction::Rates {
                            experience: d.experience_tier,
                            talent: d.talent_tier,
                            matches: d.specialization_matches,
                        },
                    )?;
                }
            }
            let mut plain = edits.clone();
            for e in &mut plain.players {
                e.development = None;
            }
            let (bytes, n) = current.edited(&plain)?;
            return Ok((bytes, n + 1));
        }
        if edits.players.iter().any(|p| p.health.is_some()) {
            let mut current = Session::from_bytes(self.path.clone(), self.save.bytes.clone())?;
            for edit in &edits.players {
                if let Some(h) = &edit.health {
                    if !self.roster.contains(&edit.id) {
                        return Err("Player is not in the human squad".into());
                    }
                    current = crate::player_rules::apply_health(&current, edit.id, h)?;
                }
            }
            let mut plain = edits.clone();
            for p in &mut plain.players {
                p.health = None;
            }
            let (bytes, n) = current.edited(&plain)?;
            return Ok((bytes, n + 1));
        }
        let s = &self.save;
        let mut changes = BTreeMap::new();
        let mut appended = vec![];
        let mut maps: BTreeMap<u32, (Vec<u32>, Vec<String>)> = BTreeMap::new();
        let mut change_count = 0;
        fn set(
            s: &Save,
            maps: &mut BTreeMap<u32, (Vec<u32>, Vec<String>)>,
            app: &mut Vec<Vec<u8>>,
            parent: u32,
            key: &str,
            value: Vec<u8>,
        ) -> Result<()> {
            if let std::collections::btree_map::Entry::Vacant(entry) = maps.entry(parent) {
                if let Value::Map(ids, keys) = s.value(parent)? {
                    entry.insert((ids.clone(), keys.clone()));
                } else {
                    return Err("Invalid editable object".into());
                }
            }
            let (ids, keys) = maps.get_mut(&parent).unwrap();
            let new_id = (s.records.len() + app.len()) as u32;
            app.push(value);
            if let Some(i) = keys.iter().position(|k| k == key) {
                ids[i] = new_id;
            } else {
                keys.push(key.into());
                ids.push(new_id);
            }
            Ok(())
        }
        if !edits.league.is_empty() {
            let league = self.domestic_league()?;
            let mut used = BTreeSet::new();
            for edit in &edits.league {
                if !used.insert(edit.id) {
                    return Err("Duplicate league club edit".into());
                }
                let club = league
                    .clubs
                    .iter()
                    .find(|c| c.id == edit.id)
                    .ok_or("Club is outside the manager's domestic league")?;
                let mut names = vec![];
                if let Some(name) = &edit.name {
                    if edit.id == self.team
                        && edits.club.as_ref().and_then(|c| c.name.as_ref()).is_some()
                    {
                        return Err("Club name edited twice".into());
                    }
                    names.push((edit.id, name));
                }
                for (id, name) in &edit.players {
                    if !club.players.iter().any(|p| p.id == *id) {
                        return Err("Player is outside the specified domestic club".into());
                    }
                    if edits
                        .players
                        .iter()
                        .any(|p| p.id == *id && p.fields.contains_key("name"))
                    {
                        return Err("Player name edited twice".into());
                    }
                    names.push((*id, name));
                }
                for (id, name) in names {
                    let name = name.trim();
                    if name.is_empty()
                        || name.chars().count() > 80
                        || name.chars().any(char::is_control)
                    {
                        return Err("League names require 1–80 printable characters".into());
                    }
                    set(
                        s,
                        &mut maps,
                        &mut appended,
                        id,
                        "name",
                        format::bytes_value(
                            3,
                            &name
                                .encode_utf16()
                                .flat_map(u16::to_le_bytes)
                                .collect::<Vec<_>>(),
                        ),
                    )?;
                    change_count += 1;
                }
            }
        }
        if let Some(edit) = &edits.manager {
            let current = self.manager_profile();
            for (key, value) in &edit.fields {
                let bytes = match key.as_str() {
                    "name" | "surname" | "country" => {
                        let v = value
                            .as_str()
                            .ok_or("Manager identity must be text")?
                            .trim();
                        if v.is_empty() || v.chars().count() > 80 || v.chars().any(char::is_control)
                        {
                            return Err(
                                "Manager identity requires 1–80 printable characters".into()
                            );
                        }
                        if key == "country" && v != current.country {
                            let defs: serde_json::Value =
                                serde_json::from_str(include_str!("../../src/manager-data.json"))
                                    .map_err(|e| e.to_string())?;
                            if !defs["countries"]
                                .as_array()
                                .ok_or("Missing country definitions")?
                                .iter()
                                .any(|c| c.as_str() == Some(v))
                            {
                                return Err("Select a valid manager nationality".into());
                            }
                        }
                        format::bytes_value(
                            3,
                            &v.encode_utf16()
                                .flat_map(u16::to_le_bytes)
                                .collect::<Vec<_>>(),
                        )
                    }
                    "level" | "experience" | "rep" => {
                        // Never create career progression in campaigns which do not use it.
                        let old = match key.as_str() {
                            "level" => current.level,
                            "experience" => current.experience,
                            _ => current.reputation,
                        }
                        .ok_or("Manager career field is unavailable in this campaign")?;
                        let n = value
                            .as_f64()
                            .ok_or("Manager progression must be numeric")?;
                        let max = if key == "level" { 99. } else { 10_000_000. };
                        if !n.is_finite() || n.fract() != 0. || !(0. ..=max).contains(&n) {
                            return Err("Manager progression is outside its supported range".into());
                        }
                        if old == n as f32 {
                            continue;
                        }
                        format::number_value(n as f32)
                    }
                    _ => return Err(format!("Unsupported manager field: {key}")),
                };
                set(s, &mut maps, &mut appended, self.manager, key, bytes)?;
                change_count += 1;
            }
            if !edit.abilities.is_empty() {
                if current.level.is_none() {
                    return Err("Manager abilities are unavailable in this campaign".into());
                }
                let (mut ids, mut keys) = match s.field(self.manager, "ability") {
                    Ok(id) => match s.value(id)? {
                        Value::Map(ids, keys) => (ids.clone(), keys.clone()),
                        _ => return Err("Unsupported manager ability object".into()),
                    },
                    Err(_) => (vec![], vec![]),
                };
                let definitions: serde_json::Value =
                    serde_json::from_str(include_str!("../../src/manager-data.json"))
                        .map_err(|e| e.to_string())?;
                let defs = definitions["abilities"]
                    .as_array()
                    .ok_or("Invalid ability definitions")?;
                let mut resulting = current.abilities.clone();
                for (key, n) in &edit.abilities {
                    let def = defs
                        .iter()
                        .find(|d| d["id"].as_str() == Some(key))
                        .ok_or("Unknown manager ability")?;
                    let max = def["max"].as_f64().ok_or("Invalid ability rank")? as f32;
                    if !n.is_finite() || n.fract() != 0. || !(0. ..=max).contains(n) {
                        return Err(format!("Invalid rank for manager ability {key}"));
                    }
                    resulting.insert(key.clone(), *n);
                }
                for def in defs {
                    if let Some(required) = def["requires"].as_str() {
                        if resulting
                            .get(def["id"].as_str().unwrap())
                            .copied()
                            .unwrap_or(0.)
                            > 0.
                            && resulting.get(required).copied().unwrap_or(0.) < 1.
                        {
                            return Err("Individual training must be learned before its dependent abilities".into());
                        }
                    }
                }
                for (key, n) in &edit.abilities {
                    let new_id = (s.records.len() + appended.len()) as u32;
                    appended.push(format::number_value(*n));
                    if let Some(i) = keys.iter().position(|k| k == key) {
                        ids[i] = new_id;
                    } else {
                        keys.push(key.clone());
                        ids.push(new_id);
                    }
                    change_count += 1;
                }
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    self.manager,
                    "ability",
                    format::map_value(&ids, &keys),
                )?;
            }
        }
        if let Some(club) = &edits.club {
            if let Some(name) = &club.name {
                if name.trim().is_empty()
                    || name.chars().count() > 80
                    || name.chars().any(char::is_control)
                {
                    return Err("Club name must contain 1–80 printable characters".into());
                }
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    self.team,
                    "name",
                    format::bytes_value(
                        3,
                        &name
                            .encode_utf16()
                            .flat_map(u16::to_le_bytes)
                            .collect::<Vec<_>>(),
                    ),
                )?;
                change_count += 1;
            }
            let old = self.facilities();
            if let Some(level) = club.stadium_level {
                validate(level, 0., 10., true)?;
                if old.stadium_level.is_none() {
                    return Err("Stadium improvements are unavailable in this save".into());
                }
                let fans = s.field(self.manager, "fans")?;
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    fans,
                    "stadiumLevel",
                    format::number_value(level),
                )?;
                change_count += 1;
            }
            if !club.improvements.is_empty() {
                let mut proposed = old.improvements.clone();
                for (key, n) in &club.improvements {
                    if !IMPROVEMENTS.contains(&key.as_str()) || !proposed.contains_key(key) {
                        return Err(format!("Unsupported improvement: {key}"));
                    }
                    validate(*n, 0., 10., true)?;
                    proposed.insert(key.clone(), *n);
                }
                for (building, staff, per_level) in [
                    ("base", &["gk", "df", "mf", "fw", "reservers"][..], 5.),
                    ("scout_center", &["deep_scout", "wide_scout"][..], 2.),
                    ("junior_school", &["junior_exp", "junior_param"][..], 2.),
                    ("infirmary", &["medic", "massagist"][..], 2.),
                ] {
                    if let Some(level) = proposed.get(building) {
                        let used: f32 = staff.iter().filter_map(|k| proposed.get(*k)).sum();
                        let relevant = club.improvements.contains_key(building)
                            || staff.iter().any(|k| club.improvements.contains_key(*k));
                        if relevant && used > level * per_level {
                            return Err(format!("{building} level {level} supports {} staff upgrade points; selected {used}. Raise the facility or lower its staff upgrades.",level*per_level));
                        }
                    }
                }
                let trainers = s.field(self.team, "trainers")?;
                let Value::Map(ids, keys) = s.value(trainers)? else {
                    return Err("Unsupported facilities structure".into());
                };
                let mut children = ids.clone();
                for (key, n) in &club.improvements {
                    let i = keys
                        .iter()
                        .position(|k| k == key)
                        .ok_or("Missing improvement")?;
                    children[i] = (s.records.len() + appended.len()) as u32;
                    appended.push(format::number_value(*n));
                    change_count += 1;
                }
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    self.team,
                    "trainers",
                    format::map_value(&children, keys),
                )?;
            }
        }
        if let Some(r) = &edits.resources {
            if r.money > 9_000_000_000_000 || r.glory > 9_000_000_000_000 || r.fans > 10_000_000 {
                return Err("Resources exceed supported limits".into());
            }
            let old = self.snapshot()?.resources;
            for (key, b, changed) in [
                ("gold", currency_value(r.money), r.money != old.money),
                ("reputation", currency_value(r.glory), r.glory != old.glory),
            ] {
                if changed {
                    set(s, &mut maps, &mut appended, self.manager, key, b)?;
                    change_count += 1;
                }
            }
            if r.fans != old.fans {
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    s.field(self.manager, "fans")?,
                    "current",
                    format::number_value(r.fans as f32),
                )?;
                change_count += 1;
            }
        }
        let mut seen = BTreeSet::new();
        for edit in &edits.players {
            if !self.roster.contains(&edit.id) || !seen.insert(edit.id) {
                return Err(
                    "Edits must target unique players on the human team's current roster".into(),
                );
            }
            let p = self.player(edit.id)?;
            validate_class_fields(&p, &edit.fields)?;
            let level = edit
                .fields
                .get("level")
                .map(|n| n.as_f64().ok_or("Expected numeric level").map(|n| n as f32))
                .transpose()?
                .unwrap_or(p.level);
            validate(level, 1., 100., true)?;
            if edit.fields.contains_key("level") || edit.fields.contains_key("experience") {
                if let Some(limit) = crate::player_rules::xp_limit(level as u32) {
                    if let Some(xp) = edit.fields.get("experience") {
                        let xp = xp.as_f64().ok_or("Expected numeric experience")? as f32;
                        if xp >= limit {
                            return Err(format!("Experience must be below {limit} at level {level}; raise the player level first"));
                        }
                    } else if p.experience >= limit {
                        set(
                            s,
                            &mut maps,
                            &mut appended,
                            edit.id,
                            "experience",
                            format::number_value((limit - 1.).max(0.)),
                        )?;
                        change_count += 1;
                    }
                }
            }
            if edit.fields.contains_key("level") || edit.attributes.is_some() {
                let attributes = edit.attributes.as_ref().unwrap_or(&p.attributes);
                validate_allocation(level, attributes)?;
            }
            for (key, value) in &edit.fields {
                let b = match key.as_str() {
                    "name" | "nation" | "look" => {
                        let t = value.as_str().ok_or("Expected text")?;
                        if t.trim().is_empty()
                            || t.chars().count() > 80
                            || t.chars().any(char::is_control)
                        {
                            return Err("Text must contain 1–80 printable characters".into());
                        }
                        if key == "look" && p.look.is_none() {
                            return Err("This player's appearance uses a binary face; text editing is unavailable".into());
                        }
                        if key == "nation" && p.nation.is_none() {
                            return Err("Nationality is inherited in this save".into());
                        }
                        if key == "name" {
                            format::bytes_value(
                                3,
                                &t.encode_utf16()
                                    .flat_map(u16::to_le_bytes)
                                    .collect::<Vec<_>>(),
                            )
                        } else {
                            format::bytes_value(2, t.as_bytes())
                        }
                    }
                    _ => {
                        let (low, high, integer) = match key.as_str() {
                            "age" => (14., 60., true),
                            "birthday" => (0., 365., true),
                            "level" => (1., 100., true),
                            "genius" => (0., 5., true),
                            "class" => (0., 15., true),
                            "class2" => (0., 15., true),
                            "class_star" => (0., 100., true),
                            "energy" => (0., 100., false),
                            "value" => (0., 20., true),
                            "experience" => (0., 10_000_000., false),
                            "number" => (1., 99., true),
                            "circlesRemain" => (0., 100., true),
                            _ => return Err(format!("Field '{key}' is not editable")),
                        };
                        let n = value.as_f64().ok_or("Expected number")? as f32;
                        validate(n, low, high, integer)?;
                        if key == "class2" && p.class2.is_none() {
                            return Err("Additional specializations are a structured list and cannot be replaced by a numeric class".into());
                        }
                        if [
                            "genius",
                            "birthday",
                            "class2",
                            "class_star",
                            "number",
                            "circlesRemain",
                        ]
                        .contains(&key.as_str())
                            && s.field(edit.id, key).is_err()
                        {
                            return Err(format!("{key} is not present in this save"));
                        }
                        format::number_value(n)
                    }
                };
                set(s, &mut maps, &mut appended, edit.id, key, b)?;
                change_count += 1;
            }
            if let Some(v) = &edit.attributes {
                if v.len() != p.attributes.len() || v.len() != 4 {
                    return Err("Expected four attributes".into());
                }
                for n in v {
                    validate(*n, 1., 300., true)?;
                }
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    edit.id,
                    "param",
                    format::vector_value(v),
                )?;
                change_count += 1;
            }
            if let Some(v) = &edit.specialization {
                if p.specialization.as_ref().map(Vec::len) != Some(v.len()) {
                    return Err("Specialization vector shape differs from the game save".into());
                }
                for n in v {
                    validate(*n, 0., 1_000_000., false)?;
                }
                set(
                    s,
                    &mut maps,
                    &mut appended,
                    edit.id,
                    "class_exp",
                    format::vector_value(v),
                )?;
                change_count += 1;
            }
            if let Some(dev) = &edit.development {
                let tree = crate::development::Tree::read(s, edit.id)?;
                let b = tree.write(s, dev, &mut appended)?;
                set(s, &mut maps, &mut appended, edit.id, "tree", b)?;
                change_count += 1;
            }
            if let Some(skills) = edit.skills.as_ref() {
                if skills.len() != p.skills.len() {
                    return Err("Skill slot count must match this player's save".into());
                }
                validate_single_talent_training(skills)?;
                let mut ids = vec![];
                let mut learned_ids = BTreeSet::new();
                for (index, skill) in skills.iter().enumerate() {
                    if index < p.skill_offset {
                        if !skill.id.is_empty() || skill.level != 0. || skill.progress.is_some() {
                            return Err(
                                "The talent initialization marker is not an editable skill slot"
                                    .into(),
                            );
                        }
                        ids.push(array(s, s.field(edit.id, "skill")?)?[index]);
                        continue;
                    }
                    if !skill.id.is_empty() && !learned_ids.insert(skill.id.clone()) {
                        return Err("A player cannot learn the same talent in two slots".into());
                    }
                    validate(skill.level, 0., 3., true)?;
                    validate_talent_unlock(&p.skills[index], skill, p.skill_caps[index])?;
                    if let Some(v) = &skill.progress {
                        if v.len() != 2 || v[0] > v[1] || skill.level >= 3. {
                            return Err("Active talent training requires two time values, remaining ≤ total, and level below 3".into());
                        }
                        for n in v {
                            validate(*n, 1., 1_000_000., false)?;
                        }
                    }
                    if !skill.id.is_empty()
                        && (!skill.id.starts_with("skill_")
                            || skill.id.len() > 60
                            || !skill
                                .id
                                .bytes()
                                .all(|x| x.is_ascii_lowercase() || x == b'_'))
                    {
                        return Err("Invalid skill identifier".into());
                    }
                    let known = [
                        "skill_cannon_kick",
                        "skill_avoid_trick",
                        "skill_roll_up",
                        "skill_far_pass",
                        "skill_pass_forward",
                        "skill_head_play",
                        "skill_strong_gk",
                        "skill_out_gk",
                        "skill_intercept",
                        "skill_reaction",
                        "skill_kick_forward",
                        "skill_throw_in",
                        "skill_corner_maple",
                    ];
                    if !skill.id.is_empty()
                        && !known.contains(&skill.id.as_str())
                        && !p.skills.iter().any(|old| old.id == skill.id)
                    {
                        return Err("This talent is not in the supported game talent list".into());
                    }
                    if !skill.id.is_empty()
                        && skill.id != p.skills[index].id
                        && !p.skill_plan.iter().any(|choice| choice.id == skill.id)
                    {
                        return Err("Choose a talent from this player's native skill draw".into());
                    }
                    if !skill.id.is_empty()
                        && skill.id != p.skills[index].id
                        && skill.level == 0.
                        && skill.progress.is_none()
                    {
                        return Err("A newly selected talent must start training; use the native training action".into());
                    }
                    if skill.id.is_empty() && (skill.level != 0. || skill.progress.is_some()) {
                        return Err(
                            "An empty talent slot must have level 0 and no active training".into(),
                        );
                    }
                    if skill.id.is_empty() && p.skills[index].id.is_empty() {
                        // Empty numeric records encode native unlocked/locked slot limits.
                        ids.push(array(s, s.field(edit.id, "skill")?)?[index]);
                    } else if skill.id.is_empty() {
                        ids.push((s.records.len() + appended.len()) as u32);
                        appended.push(format::number_value(f32::from(p.skill_caps[index])));
                    } else {
                        let mut children = vec![];
                        let mut names = vec!["id".into(), "level".into()];
                        for b in [
                            format::bytes_value(2, skill.id.as_bytes()),
                            format::number_value(skill.level),
                        ] {
                            children.push((s.records.len() + appended.len()) as u32);
                            appended.push(b);
                        }
                        if let Some(v) = &skill.progress {
                            children.push((s.records.len() + appended.len()) as u32);
                            names.push("progress".into());
                            appended.push(format::vector_value(v));
                        }
                        ids.push((s.records.len() + appended.len()) as u32);
                        appended.push(format::map_value(&children, &names));
                    }
                }
                let b = format::map_value(&ids, &vec![String::new(); ids.len()]);
                set(s, &mut maps, &mut appended, edit.id, "skill", b)?;
                change_count += 1;
            }
        }
        for (id, (ids, keys)) in maps {
            changes.insert(id, format::map_value(&ids, &keys));
        }
        let out = s.rebuild(&changes, &appended)?;
        // Independently reparse every generated file before it can reach disk.
        let checked = Self::from_bytes(self.path.clone(), out.clone())?;
        if checked.roster != self.roster {
            return Err("Internal roster validation failed".into());
        }
        Ok((out, change_count))
    }
    pub fn write(
        &self,
        edits: &Edits,
        destination: &Path,
        overwrite_source: bool,
    ) -> Result<WriteResult> {
        let (out, changes) = self.edited(edits)?;
        if changes == 0 {
            return Err("There are no changes to save".into());
        }
        let same = destination == self.path
            || (destination.exists()
                && fs::canonicalize(destination).ok() == fs::canonicalize(&self.path).ok());
        if same && !overwrite_source {
            return Err("Choose a different export path or use Save with backup".into());
        }
        let mut backup = None;
        if same {
            if hash(&fs::read(&self.path).map_err(io)?) != self.fingerprint {
                return Err(
                    "This save changed on disk after you opened it. Reopen it before saving."
                        .into(),
                );
            }
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos();
            let p = self.path.with_file_name(format!(
                "{}.touchline-{stamp}.bak",
                self.path.file_name().unwrap().to_string_lossy()
            ));
            let mut f = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&p)
                .map_err(io)?;
            f.write_all(&self.save.bytes).map_err(io)?;
            f.sync_all().map_err(io)?;
            backup = Some(p.display().to_string());
        } else if destination.exists() {
            return Err("Export path already exists. Choose a new filename.".into());
        }
        let parent = destination.parent().ok_or("Invalid destination")?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = parent.join(format!(".touchline-{stamp}.tmp"));
        let result = (|| -> Result<()> {
            let mut f = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp)
                .map_err(io)?;
            f.write_all(&out).map_err(io)?;
            f.sync_all().map_err(io)?;
            drop(f);
            if same {
                if hash(&fs::read(&self.path).map_err(io)?) != self.fingerprint {
                    return Err("The game changed the save while writing; reopen it.".into());
                }
                replace_file(&temp, destination)?;
            } else {
                fs::hard_link(&temp, destination).map_err(io)?;
                fs::remove_file(&temp).map_err(io)?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result?;
        Ok(WriteResult {
            path: destination.display().to_string(),
            backup,
            changes,
        })
    }
}
// Native skill_limits: tier 0 has no learned talents; tier 1 allows one at level 1.
// Tier 2 reads the existing talent branch; universal legacy trees unlock a second slot.
fn player_skill_caps(s: &Save, id: u32, skills: &[Skill], offset: usize) -> Vec<u8> {
    let star = optional(s, id, "class_star");
    let talent = crate::development::Tree::read(s, id)
        .ok()
        .map(|t| t.number("talent").unwrap_or(0.));
    let structured = s.field(id, "class2").is_ok();
    let limits = native_talent_limits(star, talent, structured);
    skills
        .iter()
        .enumerate()
        .map(|(i, old)| {
            if i < offset {
                return 0;
            }
            // If the tree format is unknown, retain only an existing entitlement.
            let existing =
                (old.level + if old.progress.is_some() { 1. } else { 0. }).clamp(0., 3.) as u8;
            limits
                .map(|v| v.get(i).copied().unwrap_or(0))
                .unwrap_or(existing)
        })
        .collect()
}
fn native_talent_limits(
    star: Option<f32>,
    talent: Option<f32>,
    structured: bool,
) -> Option<[u8; 2]> {
    let star = star?;
    if star <= 0. {
        return Some([0, 0]);
    }
    if star < 2. {
        return Some([1, 0]);
    }
    let talent = talent?;
    if structured {
        Some([1 + talent.clamp(0., 2.) as u8, 0])
    } else {
        Some([
            if talent > 0. { 3 } else { 1 },
            if talent > 1. { 3 } else { 0 },
        ])
    }
}
fn validate_class_fields(p: &Player, fields: &BTreeMap<String, serde_json::Value>) -> Result<()> {
    for (key, old) in [
        ("class", Some(p.class)),
        ("class_star", p.class_star),
        ("class2", p.class2),
    ] {
        if let Some(value) = fields.get(key) {
            let next = value.as_f64().ok_or("Expected numeric class field")?;
            if !next.is_finite() || old.map(f64::from) != Some(next) {
                return Err("Class, tier and specialisation points are read-only: changing them requires rebuilding the earned classes and native perk tree in the game.".into());
            }
        }
    }
    Ok(())
}
fn validate_single_talent_training(skills: &[Skill]) -> Result<()> {
    if skills
        .iter()
        .filter(|skill| skill.progress.is_some())
        .count()
        > 1
    {
        return Err("A player can train only one talent at a time; finish or cancel the active training first".into());
    }
    Ok(())
}
fn validate_talent_unlock(old: &Skill, next: &Skill, cap: u8) -> Result<()> {
    if old == next {
        return Ok(());
    }
    if (!next.id.is_empty() && cap == 0)
        || next.level > f32::from(cap)
        || (next.progress.is_some() && next.level >= f32::from(cap))
    {
        return Err(format!("This talent slot is limited by the player's tier and existing perk tree (maximum level {cap}). Training requires an unlocked next level."));
    }
    Ok(())
}

pub fn validate_allocation(level: f32, attributes: &[f32]) -> Result<()> {
    validate(level, 1., 100., true)?;
    if attributes.len() != 4 {
        return Err("Expected four attributes".into());
    }
    for n in attributes {
        validate(*n, 1., 300., true)?;
    }
    let budget = 20. + 3. * (level - 1.);
    if attributes.iter().sum::<f32>() != budget {
        return Err(format!("Level {level} requires {budget} total attribute points. Use the allocation page to redistribute points before staging a level change."));
    }
    Ok(())
}

fn validate(n: f32, low: f32, high: f32, integer: bool) -> Result<()> {
    if !n.is_finite() || n < low || n > high || (integer && n.fract() != 0.) {
        Err(format!(
            "Value must be {}{low}–{high}",
            if integer { "an integer in " } else { "in " }
        ))
    } else {
        Ok(())
    }
}
#[cfg(windows)]
fn replace_file(temp: &Path, destination: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ReplaceFileW(
            replaced: *const u16,
            replacement: *const u16,
            backup: *const u16,
            flags: u32,
            exclude: *mut std::ffi::c_void,
            reserved: *mut std::ffi::c_void,
        ) -> i32;
    }
    let dest: Vec<_> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let temp: Vec<_> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe {
        ReplaceFileW(
            dest.as_ptr(),
            temp.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn replace_file(temp: &Path, destination: &Path) -> Result<()> {
    fs::rename(temp, destination).map_err(io)
}

#[cfg(test)]
mod allocation_tests {
    use super::validate_allocation;
    #[test]
    fn game_budgets_and_caps() {
        for level in 1..=100 {
            let total = 20 + 3 * (level - 1);
            let v = [
                1.,
                1.,
                (total - 3).min(300) as f32,
                (total - 302).max(1) as f32,
            ];
            assert!(validate_allocation(level as f32, &v).is_ok());
            assert!(validate_allocation(level as f32, &[5., 5., 5., 6.]).is_err());
        }
        for v in [
            vec![0., 5., 5., 10.],
            vec![1.5, 4.5, 5., 9.],
            vec![f32::NAN, 5., 5., 5.],
            vec![1., 1., 301., 14.],
            vec![20.],
        ] {
            assert!(validate_allocation(1., &v).is_err());
        }
    }
}

#[cfg(test)]
mod tier_tests {
    use super::*;
    #[test]
    fn native_tier_unlock_limits() {
        assert_eq!(
            native_talent_limits(Some(0.), Some(2.), false),
            Some([0, 0])
        );
        assert_eq!(
            native_talent_limits(Some(1.), Some(2.), false),
            Some([1, 0])
        );
        for (rank, expected) in [(0., [1, 0]), (1., [2, 0]), (2., [3, 0])] {
            assert_eq!(
                native_talent_limits(Some(12.), Some(rank), true),
                Some(expected)
            );
        }
        assert_eq!(
            native_talent_limits(Some(12.), Some(2.), false),
            Some([3, 3])
        );
        assert_eq!(native_talent_limits(Some(12.), None, false), None);
    }
    #[test]
    fn manual_skill_edits_cannot_start_two_training_courses() {
        let mut skills = vec![
            Skill {
                id: "skill_far_pass".into(),
                level: 0.,
                progress: Some(vec![30., 30.]),
            },
            Skill {
                id: "skill_head_play".into(),
                level: 0.,
                progress: Some(vec![60., 60.]),
            },
        ];
        assert!(validate_single_talent_training(&skills).is_err());
        skills[1].progress = None;
        assert!(validate_single_talent_training(&skills).is_ok());
        skills[0].progress = None;
        assert!(validate_single_talent_training(&skills).is_ok());
    }
    #[test]
    fn talent_limits_block_grants_and_training_beyond_unlocks() {
        let empty = Skill {
            id: String::new(),
            level: 0.,
            progress: None,
        };
        let mut next = Skill {
            id: "skill_far_pass".into(),
            level: 1.,
            progress: None,
        };
        assert!(validate_talent_unlock(&empty, &next, 0).is_err());
        assert!(validate_talent_unlock(&empty, &next, 1).is_ok());
        next.progress = Some(vec![1., 2.]);
        assert!(validate_talent_unlock(&empty, &next, 1).is_err());
        assert!(validate_talent_unlock(&empty, &next, 2).is_ok());
        next.level = 3.;
        assert!(validate_talent_unlock(&empty, &next, 2).is_err());
        assert!(validate_talent_unlock(&next, &next, 0).is_ok());
    }
}
