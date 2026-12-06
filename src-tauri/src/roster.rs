//! Portable campaign state needed by field_changes and field_team.load_replace.
//! Keep member order and unnamed entries: native arrays are not JSON maps.
use crate::format::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Value {
    Null,
    Number(f64),
    Text(String),
    Vector(Vec<f32>),
    Object(Vec<(String, Value)>),
    Table(Vec<(String, Value)>),
}
impl Value {
    /// Borrow the underlying native value even when retained storage is shared.
    pub fn as_value(&self)->&Self {self}
}
#[derive(Clone, Debug, PartialEq)]
pub struct CardStatus {
    pub yellow: f32,
    pub red: f32,
    pub accumulated_yellows: f32,
    pub recovery: f32,
    pub banned: bool,
    pub current_yellow: bool,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Replacement {
    pub index: usize,
    pub class: Option<String>,
    pub score: f32,
}
#[derive(Clone, Debug, Serialize)]
pub struct KeeperEvaluation {
    pub order: Vec<usize>,
    pub scores: Vec<f32>,
    pub advise: Option<usize>,
}
#[derive(Clone, Copy, Debug)]
pub struct AutoOptions {
    pub use_quota: bool,
    pub use_energy: bool,
    pub use_score: bool,
    pub period: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct AutoFlags {
    pub remove_keeper: bool,
    pub touch_formation: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FormationRepair {
    pub use_top: bool,
    pub sticky: bool,
    /// None preserves the script's absent threshold argument.
    pub threshold: Option<f32>,
}
impl Default for CardStatus {
    fn default() -> Self {
        Self {
            yellow: 0.,
            red: 0.,
            accumulated_yellows: 0.,
            recovery: 0.,
            banned: false,
            current_yellow: true,
        }
    }
}
// Installed campaign/def/leagues.table card entries, in native member order.
// The first number is the shared competition bucket; member index + 1 is
// separately stored in campaign card vectors (league and cup names share buckets).
const CARD_COMPETITIONS: [(&str, usize); 15] = [
    ("amateur", 0),
    ("third", 0),
    ("second", 0),
    ("first", 0),
    ("premier", 0),
    ("prestige", 1),
    ("national", 1),
    ("main_cup", 2),
    ("extra_cup", 2),
    ("world_club", 2),
    ("world_qual", 3),
    ("world_final", 3),
    ("cont_qual", 3),
    ("cont_final", 3),
    ("third_cup", 2),
];
/// campaign/simulation.testCard. Negative recovery means a deferred suspension,
/// so its magnitude is reported but it does not ban the player in this match.
pub fn card_status(player: &Value, competition: &str) -> Result<CardStatus> {
    let mut status = CardStatus::default();
    let Some(card) = player.member("card") else {
        return Ok(status);
    };
    let index = CARD_COMPETITIONS
        .iter()
        .find(|(id, _)| *id == competition)
        .ok_or("Unknown native card competition")?
        .1;
    let cell = |object: &Value, key: &str| -> Result<Option<f32>> {
        match object.member(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Vector(v)) => v
                .get(index)
                .copied()
                .filter(|v| v.is_finite())
                .map(Some)
                .ok_or_else(|| "Invalid native card vector".into()),
            _ => Err("Expected native card vector".into()),
        }
    };
    if let Some(yellow) = cell(card, "card1")? {
        status.yellow = yellow.abs();
        if let Some(backup) = player.member("card_backup") {
            if let Some(old) = cell(backup, "card1")? {
                status.current_yellow = status.yellow != old.abs();
            }
        }
    }
    status.accumulated_yellows = cell(card, "card1_x2")?.unwrap_or(0.);
    status.red = cell(card, "card2")?.unwrap_or(0.);
    let recovery = cell(card, "recover")?.unwrap_or(0.);
    status.recovery = recovery.abs();
    status.banned = status.red != 0. || recovery > 0.;
    Ok(status)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FakeParameters {
    /// Native fake_param.base.param, before multiplying by 100 for campaign data.
    pub attributes: Vec<f32>,
    pub giftedness: f32,
}
impl FakeParameters {
    pub(crate) fn from_native(attributes: Value, giftedness: f32) -> Result<Self> {
        let attributes = match attributes {
            Value::Vector(v) => v,
            Value::Object(v) => v
                .iter()
                .map(|(_, v)| v.number())
                .collect::<Result<Vec<_>>>()?,
            _ => return Err("Expected native temporary base parameters".into()),
        };
        if attributes.len() > 4
            || attributes.iter().any(|v| !v.is_finite())
            || !giftedness.is_finite()
        {
            return Err("Invalid native temporary base parameters".into());
        }
        Ok(Self {
            attributes,
            giftedness,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Runtime {
    /// Native field object, preserving member order. The function-bearing patch
    /// vector is represented separately; its placeholder here stays empty.
    pub values: crate::retained_values::Retained,
    pub patches: Vec<crate::match_attributes::Patch>,
    /// Resolved for this individual player's nationality, not the club country.
    pub nation_definition: Option<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Identity {
    pub field_id: u32,
    pub manage_id: u32,
    pub link_id: u32,
    pub card: u8,
    pub injured: bool,
    pub energy: f32,
    pub position: [i32; 2],
    pub start_position: Option<[i32; 2]>,
    pub class_exp: Vec<f32>,
    pub success_count: f32,
    #[serde(default)]
    pub fake_parameters: Option<FakeParameters>,
    /// Captured baseline, including removed/disabled objects. Projected action
    /// state must be synchronized before using it for a later field reload.
    #[serde(default)]
    pub runtime: Option<Runtime>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Statistics {
    pub players: Vec<Value>,
    /// Default t_result_stat used when the native typed array grows.
    pub template: Value,
    pub trace: Value,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NationalityRules {
    /// None means the script bypasses the restriction (hotseat, national teams,
    /// no world/country, or a competition without the domestic quota).
    pub minimum_native: Option<f32>,
    /// Formation repair adds a separate smart-formation gate. None means an
    /// older capture did not read it; it must not be inferred from substitutions.
    #[serde(default)]
    pub formation_enabled: Option<bool>,
}
impl NationalityRules {
    pub fn formation_minimum(&self) -> Result<Option<f32>> {
        let Some(minimum) = self.minimum_native else {
            return Ok(None);
        };
        if !minimum.is_finite() || minimum < 0. {
            return Err("Invalid native formation nationality quota".into());
        }
        if minimum == 0. {
            return Ok(None);
        }
        match self.formation_enabled {
            Some(true) => Ok(Some(minimum)),
            Some(false) => Ok(None),
            None => Err(
                "Formation nationality policy was not captured; refresh the running game".into(),
            ),
        }
    }
}
impl Statistics {
    pub(crate) fn player_mut(&mut self, index: usize) -> Result<&mut Value> {
        if index > 4095 {
            return Err("Invalid native statistic player index".into());
        }
        if self.players.len() <= index {
            self.players.resize(index + 1, self.template.clone());
        }
        Ok(&mut self.players[index])
    }
}
/// field_team.update_man scales attributes by match_trace.red. Counting
/// runtime/disabled entries is wrong: the same object can occur twice there.
pub fn red_card_count(trace: &Value) -> Result<u32> {
    let n = match trace.member("red") {
        None | Some(Value::Null) => 0.,
        Some(v) => v.number()?,
    };
    if n < 0. || n.fract() != 0. || n > 1_000_000. {
        return Err("Invalid native red-card trace count".into());
    }
    Ok(n as u32)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FormationContext {
    pub global_hard: bool,
    pub repair_hard: bool,
    pub nation_universal: bool,
    pub nation_intercept: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReloadState {
    pub next_link_id: u32,
    pub ball_slot: i32,
    pub first_kicker_slot: usize,
    pub license_game: bool,
    pub anger_rate: f32,
    /// Preserve absence separately from a present null motivation member.
    pub motivation: Option<Value>,
    /// Also covers nationalities of substitutes not yet on the field.
    pub nation_definitions: Value,
    #[serde(default)]
    pub display_names: Option<Vec<Option<String>>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Capture {
    pub human: bool,
    pub profile: bool,
    pub local: bool,
    pub automatic: bool,
    pub top_club: bool,
    /// Absent in legacy captures; needed by automatic formation repair.
    #[serde(default)]
    pub limited_formation: Option<bool>,
    pub score: f32,
    pub match_id: Option<String>,
    pub team_fields: Vec<(String, Value)>,
    pub players: Vec<Value>,
    pub replacement: Value,
    pub active: Vec<Identity>,
    pub changed: Vec<Identity>,
    pub disabled: Vec<Identity>,
    #[serde(default)]
    pub statistics: Option<Statistics>,
    #[serde(default)]
    pub nationality: Option<NationalityRules>,
    #[serde(default)]
    pub formation_context: Option<FormationContext>,
    #[serde(default)]
    pub reload: Option<ReloadState>,
}

impl Value {
    pub(crate) fn attribute(&self, index: usize) -> Result<f32> {
        match self.required("param")? {
            Self::Vector(v) => v
                .get(index)
                .copied()
                .filter(|v| v.is_finite())
                .ok_or_else(|| "Invalid native campaign attribute".into()),
            _ => Err("Expected native campaign attributes".into()),
        }
    }
    pub(crate) fn basic_class(&self) -> Result<usize> {
        let class = self.required("class")?.number()?;
        if class.fract() != 0. || !(0. ..=3.).contains(&class) {
            return Err("Invalid native basic class".into());
        }
        Ok(class as usize)
    }
    pub(crate) fn selected_class(&self) -> Result<Option<String>> {
        self.member("class2")
            .map(|c| {
                c.required("a")?
                    .text()
                    .map(str::to_string)
                    .ok_or_else(|| "Invalid native selected class".into())
            })
            .transpose()
    }
    pub(crate) fn truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Number(v) => *v != 0.,
            Self::Text(v) => !v.is_empty(),
            Self::Object(v) => !v.is_empty(),
            Self::Vector(v) => !v.is_empty(),
            Self::Table(_) => true,
        }
    }
    pub(crate) fn placement(&self) -> Result<[f32; 2]> {
        match self.required("placement")? {
            Self::Vector(v) if v.len() == 2 && v.iter().all(|v| v.is_finite()) => Ok([v[0], v[1]]),
            _ => Err("Invalid native campaign placement".into()),
        }
    }
    pub(crate) fn member(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Object(v) | Self::Table(v) => v.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub(crate) fn member_mut(&mut self, key: &str) -> Option<&mut Value> {
        match self {
            Self::Object(v) | Self::Table(v) => {
                v.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
            }
            _ => None,
        }
    }
    pub(crate) fn put(&mut self, key: &str, value: Value) -> Result<()> {
        let (fields, allow_new) = match self {
            Self::Object(fields) => (fields, true),
            Self::Table(fields) => (fields, false),
            _ => {
                return Err("Expected native mutable roster object".into());
            }
        };
        if let Some((_, v)) = fields.iter_mut().find(|(k, _)| k == key) {
            *v = value;
        } else if allow_new {
            fields.push((key.into(), value));
        } else {
            return Err(format!("Missing native statistic field {key}"));
        }
        Ok(())
    }
    pub(crate) fn increment(&mut self, key: &str, amount: f32) -> Result<()> {
        let old = match self.member(key) {
            None | Some(Self::Null) => 0.,
            Some(v) => v.number()?,
        };
        let next = old + amount;
        if !next.is_finite() {
            return Err("Invalid native statistic total".into());
        }
        self.put(key, Self::Number(next as f64))
    }
    pub(crate) fn delete(&mut self, key: &str) -> Result<()> {
        let Self::Object(fields) = self else {
            return Err("Expected native mutable roster object".into());
        };
        if let Some(i) = fields.iter().position(|(k, _)| k == key) {
            fields.remove(i);
        }
        Ok(())
    }
    pub(crate) fn number(&self) -> Result<f32> {
        match self {
            Self::Number(v) if v.is_finite() && (*v as f32).is_finite() => Ok(*v as f32),
            _ => Err("Expected native roster number".into()),
        }
    }
    pub(crate) fn text(&self) -> Option<&str> {
        if let Self::Text(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub(crate) fn required(&self, key: &str) -> Result<&Value> {
        self.member(key)
            .ok_or_else(|| format!("Missing native roster {key}"))
    }
    fn vector_mut(&mut self) -> Result<&mut Vec<f32>> {
        if let Self::Vector(v) = self {
            Ok(v)
        } else {
            Err("Expected native roster vector".into())
        }
    }
}

/// field_changes.get_time_pos uses operation-by-operation native floats.
pub fn time_position(duration: f32, base: f32, half_duration: f32) -> Result<f32> {
    if !duration.is_finite()
        || !base.is_finite()
        || !half_duration.is_finite()
        || duration < 0.
        || base < 0.
        || half_duration <= 0.
    {
        return Err("Invalid native replacement time".into());
    }
    Ok(((duration + base) / (half_duration * 2.)).min(1.))
}

impl Capture {
    /// field_changes.auto_replacement. The caller must supply the native
    /// formation-repair engine (and its primary RNG) at the exact callback point.
    /// No fallback formation or random draws are fabricated here.
    pub fn auto_replacement<F>(
        &mut self,
        opponent_score: f32,
        options: AutoOptions,
        mut repair: F,
    ) -> Result<AutoFlags>
    where
        F: FnMut(&mut Self, FormationRepair) -> Result<()>,
    {
        if !opponent_score.is_finite() || !self.score.is_finite() || options.period > 2 {
            return Err("Invalid native automatic replacement context".into());
        }
        let mut next = self.clone();
        let flags = next.auto_replacement_inner(opponent_score, options, &mut repair)?;
        *self = next;
        Ok(flags)
    }
    fn auto_replacement_inner<F>(
        &mut self,
        opponent_score: f32,
        options: AutoOptions,
        repair: &mut F,
    ) -> Result<AutoFlags>
    where
        F: FnMut(&mut Self, FormationRepair) -> Result<()>,
    {
        let mut flags = AutoFlags::default();
        let outgoing_red: Vec<_> = self
            .active
            .iter()
            .filter(|p| p.card == 2)
            .map(|p| p.manage_id as usize)
            .collect();
        for id in outgoing_red {
            self.undo_pending_outgoing(id)?;
        }
        if options.use_quota {
            for id in 0..self.players.len() {
                if self.players[id].placement()? != [3., 0.]
                    || !card_status(&self.players[id], self.match_id.as_deref().unwrap_or(""))?
                        .banned
                {
                    continue;
                }
                for outgoing in 0..self.players.len() {
                    self.undo_pending_outgoing(outgoing)?;
                }
                if self.replacement.required("change_left")?.number()? != 0. {
                    // find_replace_gk calls evaluate_gk(field=1), whose eligible
                    // list consists only of on-field players. For every valid,
                    // nonempty list its next placement.b>=0 guard returns.
                    let keepers = self.evaluate_keeper(true, false)?;
                    let best = *keepers
                        .order
                        .first()
                        .ok_or("Native keeper evaluation has no eligible field player")?;
                    if self.players[best].placement()?[1] < 0. {
                        return Err("Native goalkeeper field-filter invariant failed".into());
                    }
                }
            }
        }
        if options.use_quota && self.replacement.required("change_left")?.number()? != 0. {
            let mut outgoing = vec![];
            for (id, player) in self.players.iter().enumerate() {
                if player.placement()?[1] < 0.
                    || player.member("replace").is_some()
                    || card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned
                {
                    continue;
                }
                let key = if player.member("trauma").is_some_and(Value::truthy) {
                    Some(-1.)
                } else {
                    let energy = player.required("energy")?.number()?;
                    if energy < 30. || (options.use_energy && energy <= 60.) {
                        Some(energy)
                    } else {
                        None
                    }
                };
                if let Some(key) = key {
                    outgoing.push((id, key));
                }
            }
            outgoing.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            for (id, _) in outgoing {
                if self.players[id].placement()? == [3., 0.] {
                    flags.remove_keeper = true;
                    if self.top_club {
                        flags.touch_formation = true;
                    }
                } else {
                    flags.touch_formation = true;
                }
                if let Some(src) = self.find_replacement(id, false, false)? {
                    self.insert_inner(id, src.index, src.class.as_deref(), false)?;
                    if self.replacement.required("change_left")?.number()? == 0. {
                        break;
                    }
                }
            }
        }
        for id in 0..self.players.len() {
            if self.players[id].placement()?[1] < 0.
                || self.players[id].member("replace").is_some()
                || !card_status(&self.players[id], self.match_id.as_deref().unwrap_or(""))?.banned
            {
                continue;
            }
            flags.touch_formation = true;
            if self.players[id].placement()? == [3., 0.] {
                flags.remove_keeper = true;
                if let Some(src) = self.find_replacement(id, true, false)? {
                    self.insert_inner(id, src.index, src.class.as_deref(), true)?;
                }
            }
        }
        let diff = self.score - opponent_score;
        if options.use_score && options.use_quota && self.top_club && diff < 0. {
            flags.touch_formation = true;
        }
        let mut top = self.top_club;
        if self
            .limited_formation
            .ok_or("Missing native limited-formation setting")?
        {
            if options.use_score {
                if self.top_club {
                    flags.touch_formation = true;
                } else {
                    if diff <= 0. {
                        flags.touch_formation = true;
                    }
                    if diff <= -2. {
                        top = true;
                    }
                }
            } else {
                flags.touch_formation = false;
            }
        }
        self.recover_placement()?;
        if flags.touch_formation && options.use_quota {
            repair(
                self,
                FormationRepair {
                    use_top: top,
                    sticky: self.profile,
                    threshold: if options.period == 1 && self.profile {
                        Some(1.2_f32)
                    } else {
                        None
                    },
                },
            )?;
        }
        Ok(flags)
    }
    /// def.formation.evaluate_gk. Candidate filtering deliberately follows the
    /// script's field/secondary switches; scoring never multiplies by energy.
    pub fn evaluate_keeper(&self, field: bool, secondary: bool) -> Result<KeeperEvaluation> {
        let mut candidates = vec![];
        let mut current_score = 0_f32;
        for (index, player) in self.players.iter().enumerate() {
            let mut score = player.attribute(2)?;
            let star = player.required("class_star")?.number()?;
            score *= if player.basic_class()? == 0 && star > 0. {
                if star == 1. {
                    1.1_f32
                } else {
                    1.5
                }
            } else {
                0.5
            };
            let Value::Object(skills) = player.required("skill")? else {
                return Err("Expected native campaign skills".into());
            };
            for (_, skill) in skills {
                if !matches!(skill, Value::Object(_) | Value::Table(_)) {
                    continue;
                }
                if matches!(
                    skill.required("id")?.text(),
                    Some("skill_reaction" | "skill_out_gk" | "skill_strong_gk")
                ) {
                    score += skill.required("level")?.number()? * 10.;
                }
            }
            if !score.is_finite() {
                return Err("Invalid native goalkeeper score".into());
            }
            let pos = player.placement()?;
            if (pos[1] >= 0. && !field)
                || (pos[1] < 0. && field)
                || (pos[1] == -2. && !secondary)
                || player.member("replace").is_some()
                || player.member("trauma").is_some_and(Value::truthy)
                || card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned
            {
                continue;
            }
            if pos == [3., 0.] {
                current_score = score;
            }
            candidates.push((index, score));
        }
        candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let advise = candidates
            .first()
            .filter(|(_, score)| *score > current_score * 1.2_f32)
            .map(|(id, _)| *id);
        Ok(KeeperEvaluation {
            order: candidates.iter().map(|(id, _)| *id).collect(),
            scores: candidates.iter().map(|(_, v)| *v).collect(),
            advise,
        })
    }
    /// Complete def.formation.find_replace, including its goalkeeper fast path.
    pub fn find_replacement(
        &self,
        dst: usize,
        field: bool,
        secondary: bool,
    ) -> Result<Option<Replacement>> {
        let destination = self
            .players
            .get(dst)
            .ok_or("Missing native replacement destination")?;
        let position = destination.placement()?;
        if !field && position == [3., 0.] {
            let keeper = self.evaluate_keeper(false, secondary)?;
            if let Some(index) = keeper.advise {
                return Ok(Some(Replacement {
                    index,
                    class: self.players[index].selected_class()?,
                    score: keeper.scores[0],
                }));
            }
        }
        let native_only = !self.allows_foreign_replacement(Some(dst))?;
        let base = ["gk", "df", "mf", "fw"][destination.basic_class()?];
        let selected = destination.selected_class()?.unwrap_or_else(|| base.into());
        let attribute = if selected == "dm" {
            2
        } else {
            [2, 2, 1, 0][destination.basic_class()?]
        };
        let mut best_score = 0_f32;
        let mut best = None;
        for (index, player) in self.players.iter().enumerate() {
            if index == dst {
                continue;
            }
            let pos = player.placement()?;
            if (pos[1] >= 0. && !field)
                || (pos[1] < 0. && field)
                || (pos[1] == -2. && !secondary)
                || player.member("replace").is_some()
                || player.member("trauma").is_some_and(Value::truthy)
                || card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned
            {
                continue;
            }
            if native_only && player.required("nation")? != self.country()? {
                continue;
            }
            let mut score = player.attribute(attribute)?;
            if let Some(classes) = player.member("class2") {
                let Value::Object(classes) = classes else {
                    return Err("Expected native learned classes".into());
                };
                for (_, class) in classes {
                    let class = class.text().ok_or("Invalid native learned class")?;
                    let score = score
                        + if class == selected {
                            30.
                        } else if specialist_base(class)? == Some(base) {
                            20.
                        } else {
                            0.
                        };
                    if !score.is_finite() {
                        return Err("Invalid native replacement score".into());
                    }
                    if score > best_score {
                        best_score = score;
                        best = Some(Replacement {
                            index,
                            class: Some(class.into()),
                            score,
                        });
                    }
                }
            } else {
                let class = ["gk", "df", "mf", "fw"][player.basic_class()?];
                if class == base {
                    score += 20.;
                }
                if position != [0., 3.] && class == "gk" {
                    score *= 0.15_f32;
                }
                if !score.is_finite() {
                    return Err("Invalid native replacement score".into());
                }
                if score > best_score {
                    best_score = score;
                    best = Some(Replacement {
                        index,
                        class: None,
                        score,
                    });
                }
            }
        }
        Ok(best)
    }
    fn country(&self) -> Result<&Value> {
        self.team_fields
            .iter()
            .find(|(key, _)| key == "country")
            .map(|(_, v)| v)
            .ok_or_else(|| "Missing native team country".into())
    }
    /// init_team.legionary_changes subtracts a domestic destination even when
    /// that destination was already excluded from the eligible field count.
    pub fn allows_foreign_replacement(&self, dst: Option<usize>) -> Result<bool> {
        let rule = self
            .nationality
            .as_ref()
            .ok_or("Missing native nationality rules")?;
        let Some(minimum) = rule.minimum_native else {
            return Ok(true);
        };
        if !minimum.is_finite() || minimum < 0. {
            return Err("Invalid native nationality quota".into());
        }
        let country = self.country()?;
        let mut native = 0_f32;
        for player in &self.players {
            if player.placement()?[1] < 0.
                || player.member("trauma").is_some_and(Value::truthy)
                || card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned
            {
                continue;
            }
            if player.required("nation")? == country {
                native += 1.;
            }
        }
        if let Some(dst) = dst {
            if self
                .players
                .get(dst)
                .ok_or("Missing native replacement destination")?
                .required("nation")?
                == country
            {
                native -= 1.;
            }
        }
        Ok(native >= minimum)
    }
    pub fn native_substitutes(&self) -> Result<usize> {
        let country = self.country()?;
        let mut count = 0;
        for player in &self.players {
            if player.placement()?[1] != -1.
                || player.member("trauma").is_some_and(Value::truthy)
                || card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned
                || player.member("replace").is_some_and(Value::truthy)
            {
                continue;
            }
            if player.required("nation")? == country {
                count += 1;
            }
        }
        Ok(count)
    }
    /// init_team.force_recover_placement, with the native default bench row -1.
    pub fn recover_placement(&mut self) -> Result<()> {
        self.recover_placement_at(-1.)
    }
    /// Native kickoff explicitly passes -2, so banned bench players and the
    /// existing reserve row are collected as well. Preserve native duplicate
    /// entries and lateral gaps when both exclusion conditions select a man.
    pub fn recover_placement_at(&mut self, pos:f32) -> Result<()> {
        if !matches!(pos,-1. | -2.) {return Err("Unsupported native recovery row".into());}
        let country = self.country()?;
        let mut extra = vec![];
        for (id, player) in self.players.iter().enumerate() {
            if player.placement()?[1] <= pos {
                continue;
            }
            if card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned {
                extra.push(id);
            }
            if player.member("trauma").is_some_and(Value::truthy)
                && player.required("nation")? == country
                && !self.allows_foreign_replacement(None)?
                && self.native_substitutes()? == 0
            {
                extra.push(id);
            }
        }
        for (id, player) in self.players.iter().enumerate() {
            if player.placement()?[1] == pos {
                extra.push(id);
            }
        }
        let mut next = self.clone();
        // Native extra[i].placement = [i, pos]. The VM's loop register is
        // incremented in place, so its initial zero is not a constant x.
        for (index, id) in extra.into_iter().enumerate() {
            next.players[id].put("placement", Value::Vector(vec![index as f32, pos]))?;
        }
        *self = next;
        Ok(())
    }
    /// init_team.updateOrder orders the entire campaign squad, including bench
    /// and reserve rows. It has different keys from the eleven-player lineup.
    pub fn update_order(&mut self) -> Result<()> {
        if !self.team_fields.iter().any(|(key, _)| key == "order") {
            return Err("Missing native squad order".into());
        }
        let mut keys = vec![];
        for (id, player) in self.players.iter().enumerate() {
            let p = player.placement()?;
            let key = if p[1] >= 0. {
                p[0] + p[1] * 7.
            } else {
                let class = if player
                    .member("class_star")
                    .map(Value::number)
                    .transpose()?
                    .unwrap_or(0.)
                    > 0.
                {
                    player.required("class")?.number()?
                } else {
                    4.
                };
                (100. + -p[1] * 100.) + class
            };
            if !key.is_finite() {
                return Err("Invalid native squad order key".into());
            }
            keys.push((id, key));
        }
        keys.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        self.set_team_field(
            "order",
            Value::Vector(keys.into_iter().map(|(id, _)| id as f32).collect()),
        );
        Ok(())
    }
    /// Full field_team.save_team, including force-recovery's campaign ordering.
    pub fn save_team(&mut self, force_recover: bool) -> Result<()> {
        if !force_recover {
            return self.save_field_state();
        }
        let mut next = self.clone();
        next.save_field_state()?;
        next.recover_placement()?;
        next.update_order()?;
        *self = next;
        Ok(())
    }
    fn set_team_field(&mut self, key: &str, value: Value) {
        if let Some((_, v)) = self.team_fields.iter_mut().find(|(k, _)| k == key) {
            *v = value;
        } else {
            self.team_fields.push((key.into(), value));
        }
    }
    /// field_team.insert_card and simulation.insertCard during a live match.
    /// Runtime red-card flags and campaign deferred recovery are distinct.
    pub fn insert_card(&mut self, field_id: u32, card: u8, recovery: f32) -> Result<()> {
        if !(1..=2).contains(&card) || !recovery.is_finite() || recovery < 0. {
            return Err("Invalid native card update".into());
        }
        let mut next = self.clone();
        let man = next
            .active
            .iter_mut()
            .find(|p| p.field_id == field_id)
            .ok_or("Missing native field player")?;
        let id = man.manage_id as usize;
        man.card = card;
        let (competition, bucket) = CARD_COMPETITIONS
            .iter()
            .enumerate()
            .find(|(_, (name, _))| Some(*name) == next.match_id.as_deref())
            .map(|(i, (_, bucket))| ((i + 1) as f32, *bucket))
            .ok_or("Unknown native card competition")?;
        let stats = next
            .statistics
            .as_mut()
            .ok_or("Missing native match statistics")?;
        stats
            .trace
            .increment(if card == 2 { "red" } else { "yellow" }, 1.)?;
        let stat = stats.player_mut(id)?;
        if !matches!(stat, Value::Null) {
            stat.increment(if card == 2 { "card2" } else { "card1" }, 1.)?;
        }
        let player = next
            .players
            .get_mut(id)
            .ok_or("Missing native campaign player")?;
        if player.member("card").is_none() {
            // simulation.insertCard constructs init_footballer.t_card. Native
            // typed members remain present as null until a bucket is needed.
            player.put("card", Value::Table(
                ["card1", "card1_x2", "card2", "recover"].into_iter()
                    .map(|key| (key.into(), Value::Null)).collect()
            ))?;
        }
        let cards = player.member_mut("card").unwrap();
        let mut recovery = recovery;
        if card == 1 {
            if card_vector(cards, "card1", bucket)?[bucket] != 0. {
                card_vector(cards, "card1_x2", bucket)?[bucket] = competition;
                clear_yellow(cards, bucket)?;
                // Two yellows accumulated across matches use x2_tour, which
                // overrides the caller's recovery value.
                recovery = 1.;
            } else {
                card_vector(cards, "card1", bucket)?[bucket] = -competition;
            }
        } else {
            card_vector(cards, "card2", bucket)?[bucket] = competition;
            clear_yellow(cards, bucket)?;
            if recovery == 0. {
                recovery = 1.;
            }
        }
        if recovery != 0. {
            let recover = card_vector(cards, "recover", bucket)?;
            recover[bucket] = (-recovery).min(recover[bucket]);
        }
        if recovery != 0. && !next.profile {
            next.set_team_field("check_squad", Value::Number(1.));
        }
        *self = next;
        Ok(())
    }
    /// Store an already resolved injury; its random draw remains owned by the
    /// contact resolver, so this campaign callback consumes no extra RNG.
    pub fn insert_injury(
        &mut self,
        field_id: u32,
        recovery: f32,
        duration: f32,
        campaign_energy: Option<f32>,
    ) -> Result<()> {
        if !recovery.is_finite()
            || recovery < 0.
            || !duration.is_finite()
            || duration < 0.
            || campaign_energy.is_some_and(|v| !v.is_finite())
        {
            return Err("Invalid native campaign injury".into());
        }
        let mut next = self.clone();
        let man = next
            .active
            .iter_mut()
            .find(|p| p.field_id == field_id)
            .ok_or("Missing native field player")?;
        man.injured = true;
        let id = man.manage_id as usize;
        let player = next
            .players
            .get_mut(id)
            .ok_or("Missing native campaign player")?;
        player.put("trauma", Value::Number(1.))?;
        player.put("trauma_recover", Value::Number(recovery as f64))?;
        if let Some(energy) = campaign_energy {
            player.put("energy", Value::Number(energy as f64))?;
        }
        let stats = next
            .statistics
            .as_mut()
            .ok_or("Missing native match statistics")?;
        let stat = stats.player_mut(id)?;
        if !matches!(stat, Value::Null) {
            stat.increment("trauma", 1.)?;
            stat.increment("absent", duration)?;
            if next.profile {
                stat.increment("trauma_list", duration)?;
            }
        }
        // action.check_violation increments this after insert_trauma returns.
        stats.trace.increment("trauma", 1.)?;
        if !next.profile {
            next.set_team_field("check_squad", Value::Number(1.));
        }
        *self = next;
        Ok(())
    }
    /// field_team.gather_order returns CAMPAIGN indices, ordered by native
    /// placement x*7+y. It does not return placement vectors or old field IDs.
    pub fn gather_order(&self) -> Result<Vec<usize>> {
        let mut eligible = vec![];
        for (id, player) in self.players.iter().enumerate() {
            if player.member("trauma").is_some_and(Value::truthy) {
                continue;
            }
            let Value::Vector(p) = player.required("placement")? else {
                return Err("Expected native campaign placement".into());
            };
            if p.len() != 2 || p.iter().any(|v| !v.is_finite()) {
                return Err("Invalid native campaign placement".into());
            }
            if p[1] < 0. {
                continue;
            }
            if card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned {
                continue;
            }
            let key = p[1] * 7. + p[0];
            if !key.is_finite() {
                return Err("Invalid native formation key".into());
            }
            eligible.push((id, key));
        }
        eligible.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        Ok(eligible.into_iter().take(11).map(|(id, _)| id).collect())
    }
    /// field_team.load_man_pos mirrors both axes for side one.
    pub fn field_start_position(&self, manage_id: usize, side: u8) -> Result<[i32; 2]> {
        if side > 1 {
            return Err("Invalid native field side".into());
        }
        let Value::Vector(p) = self
            .players
            .get(manage_id)
            .ok_or("Missing native campaign player")?
            .required("placement")?
        else {
            return Err("Expected native campaign placement".into());
        };
        if p.len() != 2
            || p.iter().any(|v| !v.is_finite() || v.fract() != 0.)
            || !(0. ..=6.).contains(&p[0])
            || !(0. ..=11.).contains(&p[1])
        {
            return Err("Invalid native starting placement".into());
        }
        Ok(if side == 0 {
            [p[1] as i32, p[0] as i32]
        } else {
            [11 - p[1] as i32, 6 - p[0] as i32]
        })
    }
    /// field_team.save_team(force_recover=0): save the active field cohort only.
    /// Formation recovery/updateOrder belongs to the separate force_recover=1
    /// continuation and must run before a full native field reload.
    pub fn save_field_state(&mut self) -> Result<()> {
        let mut next = self.clone();
        for man in &mut next.active {
            if !man.energy.is_finite() || man.class_exp.iter().any(|v| !v.is_finite()) {
                return Err("Invalid native field state".into());
            }
            let player = next
                .players
                .get_mut(man.manage_id as usize)
                .ok_or("Missing native campaign player")?;
            if !man.injured {
                player.put("energy", Value::Number(man.energy as f64))?;
            }
            if player.member("class_exp").is_some() {
                let accumulated = match player.member("class_exp2") {
                    None => man.class_exp.clone(),
                    Some(Value::Vector(values)) if values.len() == man.class_exp.len() => values
                        .iter()
                        .zip(&man.class_exp)
                        .map(|(a, b)| *a + *b)
                        .collect(),
                    _ => return Err("Invalid native accumulated positional XP".into()),
                };
                if accumulated.iter().any(|v| !v.is_finite()) {
                    return Err("Invalid native accumulated positional XP".into());
                }
                player.put("class_exp2", Value::Vector(accumulated))?;
            }
            // This clear is outside the campaign class_exp existence branch.
            man.class_exp.fill(0.);
            if let Some(runtime) = &mut man.runtime {
                runtime
                    .values
                    .put("class_exp", Value::Vector(man.class_exp.clone()))?;
            }
            if let Some(fake) = &man.fake_parameters {
                if !fake.giftedness.is_finite()
                    || fake
                        .attributes
                        .iter()
                        .any(|v| !v.is_finite() || !(*v * 100.).is_finite())
                {
                    return Err("Invalid native temporary player parameters".into());
                }
                if let Some(parameters) = player.member_mut("param_f") {
                    let parameters = parameters.vector_mut()?;
                    if parameters.len() < fake.attributes.len() {
                        return Err("Invalid native temporary attribute vector".into());
                    }
                    for (dst, src) in parameters.iter_mut().zip(&fake.attributes) {
                        *dst = *src * 100.;
                    }
                }
                if player.member("genius_f").is_some() {
                    player.put("genius_f", Value::Number(fake.giftedness as f64))?;
                }
            }
        }
        *self = next;
        Ok(())
    }
    /// field_changes.test_changes_required uses campaign counters plus the
    /// current field cohort; historical changed/disabled players are excluded.
    pub fn changes_required(&self) -> Result<bool> {
        Ok(self.replacement.required("loaded")?.number()?
            != self.replacement.required("required")?.number()?
            || self.active.iter().any(|p| p.injured || p.card == 2))
    }
    /// Resolve field_changes.find_replace_link before field IDs are reassigned.
    /// A substitute inherits the predecessor's current position and stable link
    /// identity, potentially through multiple earlier replacement pairs.
    pub fn replacement_predecessor(&self, manage_id: u32) -> Result<Option<&Identity>> {
        let Value::Vector(links) = self.replacement.required("link")? else {
            return Err("Expected native replacement links".into());
        };
        if links.len() % 2 != 0 {
            return Err("Invalid native replacement link count".into());
        }
        let mut target = manage_id;
        for pair in links.chunks_exact(2).rev() {
            if pair.iter().any(|v| {
                !v.is_finite() || *v < 0. || v.fract() != 0. || *v as usize >= self.players.len()
            }) {
                return Err("Invalid native replacement identity".into());
            }
            let a = pair[0] as u32;
            let b = pair[1] as u32;
            let predecessor = if b == target {
                a
            } else if a == target {
                b
            } else {
                continue;
            };
            // Native man_map precedes used_map. Active entries also overwrite
            // changed-list entries when used_map is built.
            if let Some(found) = self
                .active
                .iter()
                .find(|p| p.manage_id == predecessor)
                .or_else(|| self.changed.iter().find(|p| p.manage_id == predecessor))
            {
                return Ok(Some(found));
            }
            target = predecessor;
        }
        Ok(None)
    }
    /// field_changes.saveReplacementBackup only appends when links, placements,
    /// existing classes, or replacement markers change. Time/quota alone do not
    /// create a new backup, and a previously absent class is ignored.
    pub fn save_replacement_backup(&mut self, time: f32) -> Result<bool> {
        if !time.is_finite() || !(0. ..=1.).contains(&time) {
            return Err("Invalid native replacement save time".into());
        }
        let mut placement = Vec::with_capacity(self.players.len());
        let mut classes = Vec::with_capacity(self.players.len());
        let mut replace = Vec::with_capacity(self.players.len());
        for p in &self.players {
            let position = if matches!(p, Value::Null) {
                Value::Null
            } else {
                p.required("placement")?.clone()
            };
            placement.push((String::new(), position));
            classes.push((
                String::new(),
                match p.member("class2") {
                    Some(c) => c.required("a")?.clone(),
                    None => Value::Null,
                },
            ));
            replace.push((
                String::new(),
                // VM getValue(object, key) returns numeric zero for an absent
                // member (builtin 0x1401C2520), not a null value.
                p.member("replace").cloned().unwrap_or(Value::Number(0.)),
            ));
        }
        let data = Value::Object(vec![
            (
                "change_left".into(),
                self.replacement.required("change_left")?.clone(),
            ),
            ("link".into(), self.replacement.required("link")?.clone()),
            ("saved".into(), Value::Number(time as f64)),
            ("loaded".into(), Value::Null),
            ("placement".into(), Value::Object(placement)),
            ("class".into(), Value::Object(classes)),
            ("replace".into(), Value::Object(replace)),
        ]);
        let Value::Object(backups) = self.replacement.required("backup")? else {
            return Err("Expected native replacement backups".into());
        };
        if let Some((_, previous)) = backups.last() {
            if !backup_changed(previous, &data)? {
                return Ok(false);
            }
        }
        let Value::Object(backups) = self.replacement.member_mut("backup").unwrap() else {
            unreachable!()
        };
        backups.push((String::new(), data));
        Ok(true)
    }
    /// teamListChanges.test_replace for a NEW bench-to-field substitution.
    /// Field swaps and pending-pair undo are separate manager operations.
    /// This predicate does not stage or commit a change.
    pub fn can_manual_substitute(&self, outgoing: usize, incoming: usize) -> Result<bool> {
        if outgoing == incoming {
            return Ok(false);
        }
        let dst = self
            .players
            .get(outgoing)
            .ok_or("Missing outgoing manual substitute")?;
        let src = self
            .players
            .get(incoming)
            .ok_or("Missing incoming manual substitute")?;
        if dst.placement()?[1] < 0. || src.placement()?[1] != -1. {
            return Ok(false);
        }
        for player in [dst, src] {
            if card_status(player, self.match_id.as_deref().unwrap_or(""))?.banned
                || player.member("replace").is_some_and(Value::truthy)
            {
                return Ok(false);
            }
        }
        if src.member("trauma").is_some_and(Value::truthy) {
            return Ok(false);
        }
        let left = self.replacement.required("change_left")?.number()?;
        if !left.is_finite() || left < 0. {
            return Err("Invalid manual substitution allowance".into());
        }
        if left == 0. {
            return Ok(false);
        }
        let country = self.country()?;
        if dst.required("nation")? == country && src.required("nation")? != country {
            let rule = self
                .nationality
                .as_ref()
                .ok_or("Missing native manual substitution nationality rules")?;
            if let Some(minimum) = rule.minimum_native {
                if !minimum.is_finite() || minimum < 0. {
                    return Err("Invalid native nationality quota".into());
                }
                // Manager legionary_limit counts ALL domestic field placements,
                // including injured/banned players, unlike legionary_changes.
                let mut native = 0_f32;
                for player in &self.players {
                    if player.placement()?[1] >= 0. && player.required("nation")? == country {
                        native += 1.;
                    }
                }
                if native - 1. < minimum {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    /// Validate and stage a new manual bench substitution atomically.
    /// Retains the incoming player's selected class, like manager drag/drop.
    pub fn stage_manual_substitution(&mut self, outgoing: usize, incoming: usize) -> Result<()> {
        if !self.can_manual_substitute(outgoing, incoming)? {
            return Err("This bench substitution is not legal in the captured match".into());
        }
        let mut next = self.clone();
        let required = next.replacement.required("required")?.clone();
        next.insert_replacement(outgoing, incoming, None, false)?;
        // Manager add_replace stages links/placements but does not increment
        // required. Only push_changes publishes the latest BACKUP INDEX.
        next.replacement.put("required", required)?;
        *self = next;
        Ok(())
    }
    /// Manager onWindowClose(complete=1), followed by ordinary push_changes.
    /// Publish the newest saved backup; field players remain unchanged until
    /// native load_changes is actually invoked by the match controller.
    pub fn confirm_manual_substitutions(&mut self, time: f32) -> Result<()> {
        let mut next = self.clone();
        next.save_replacement_backup(time)?;
        let Value::Object(backups) = next.replacement.required("backup")? else {
            return Err("Expected native replacement backups".into());
        };
        let latest = backups
            .len()
            .checked_sub(1)
            .ok_or("Missing native initial replacement backup")?;
        next.replacement
            .put("required", Value::Number(latest as f64))?;
        *self = next;
        Ok(())
    }
    /// Native placement/class swap. `field` means an internal field-player
    /// exchange, so it consumes neither a substitute nor a replacement link.
    pub fn insert_replacement(
        &mut self,
        dst: usize,
        src: usize,
        class: Option<&str>,
        field: bool,
    ) -> Result<()> {
        let mut next = self.clone();
        next.insert_inner(dst, src, class, field)?;
        *self = next;
        Ok(())
    }
    fn insert_inner(
        &mut self,
        dst: usize,
        src: usize,
        class: Option<&str>,
        field: bool,
    ) -> Result<()> {
        if dst == src || dst >= self.players.len() || src >= self.players.len() {
            return Err("Invalid native replacement pair".into());
        }
        let src_pos = self.players[src].required("placement")?.clone();
        let dst_pos = self.players[dst].required("placement")?.clone();
        self.players[src].put("placement", dst_pos)?;
        self.players[dst].put("placement", src_pos)?;
        if let Some(class) = class.filter(|s| !s.is_empty()) {
            let classes = self.players[src]
                .member_mut("class2")
                .ok_or("Missing replacement classes")?;
            let Value::Object(entries) = classes else {
                return Err("Expected native replacement classes".into());
            };
            let primary = entries
                .iter()
                .position(|(key, _)| key == "a")
                .ok_or("Missing primary replacement class")?;
            let selected = entries
                .iter()
                .position(|(_, v)| v.text() == Some(class))
                .ok_or("Replacement has not learned the selected class")?;
            entries[primary].0.clear();
            entries[selected].0 = "a".into();
        }
        if !field {
            self.players[dst].put("replace", Value::Text("del_pending".into()))?;
            self.players[src].put("replace", Value::Text("add_pending".into()))?;
            self.replacement
                .member_mut("link")
                .ok_or("Missing replacement links")?
                .vector_mut()?
                .extend([dst as f32, src as f32]);
            let left = self.replacement.required("change_left")?.number()?;
            let required = self.replacement.required("required")?.number()?;
            self.replacement
                .put("change_left", Value::Number((left - 1.) as f64))?;
            self.replacement
                .put("required", Value::Number((required + 1.) as f64))?;
        }
        Ok(())
    }
    /// undo_replace_del only cancels an uncommitted outgoing substitution.
    pub fn undo_pending_outgoing(&mut self, dst: usize) -> Result<bool> {
        let player = self
            .players
            .get(dst)
            .ok_or("Missing outgoing replacement player")?;
        if player.member("replace").and_then(Value::text) != Some("del_pending") {
            return Ok(false);
        }
        let mut next = self.clone();
        next.undo_inner(dst)?;
        *self = next;
        Ok(true)
    }
    fn undo_inner(&mut self, player: usize) -> Result<()> {
        let Value::Vector(links) = self.replacement.required("link")? else {
            return Err("Expected native replacement links".into());
        };
        if links.len() % 2 != 0 {
            return Err("Invalid native replacement link count".into());
        }
        let index = (0..links.len() / 2)
            .rev()
            .find(|i| links[2 * i] == player as f32 || links[2 * i + 1] == player as f32)
            .ok_or("Missing pending replacement link")?;
        let pair = [links[2 * index], links[2 * index + 1]];
        let other = if pair[0] == player as f32 {
            pair[1]
        } else {
            pair[0]
        };
        if other.fract() != 0. || other < 0. || other as usize >= self.players.len() {
            return Err("Invalid pending replacement identity".into());
        }
        let other = other as usize;
        let first = self.players[player].required("placement")?.clone();
        let second = self.players[other].required("placement")?.clone();
        self.replacement
            .member_mut("link")
            .unwrap()
            .vector_mut()?
            .drain(2 * index..2 * index + 2);
        let left = self.replacement.required("change_left")?.number()?;
        self.replacement
            .put("change_left", Value::Number((left + 1.) as f64))?;
        for id in [player, other] {
            self.players[id].delete("replace")?;
        }
        self.players[player].put("placement", second)?;
        self.players[other].put("placement", first)?;
        // Native undo does NOT decrement required or restore class-key names.
        Ok(())
    }
    pub fn finalize_pending(&mut self, time: f32) -> Result<bool> {
        if !time.is_finite() || !(0. ..=1.).contains(&time) {
            return Err("Invalid native replacement load time".into());
        }
        let mut next = self.clone();
        let changed = next.finalize_inner(time)?;
        *self = next;
        Ok(changed)
    }
    fn finalize_inner(&mut self, time: f32) -> Result<bool> {
        let Value::Object(backups) = self.replacement.required("backup")? else {
            return Err("Expected native replacement backups".into());
        };
        let last = &backups.last().ok_or("Missing native replacement backup")?.1;
        if !matches!(last.required("loaded")?, Value::Null) {
            return Ok(false);
        }
        let mut marks = vec![];
        for p in &mut self.players {
            if matches!(p, Value::Null) {
                marks.push(None);
                continue;
            }
            match p.member("replace").and_then(Value::text) {
                Some("add_pending") => p.delete("replace")?,
                Some("del_pending") => p.put("replace", Value::Text("del".into()))?,
                _ => (),
            }
            marks.push(Some(p.member("replace").cloned().unwrap_or(Value::Number(0.))));
        }
        let Value::Object(backups) = self.replacement.member_mut("backup").unwrap() else {
            unreachable!()
        };
        let last = &mut backups.last_mut().unwrap().1;
        last.put("loaded", Value::Number(time as f64))?;
        let Value::Object(replace) = last
            .member_mut("replace")
            .ok_or("Missing backup replacement array")?
        else {
            return Err("Expected backup replacement array".into());
        };
        if replace.len() != marks.len() {
            return Err("Invalid backup replacement array size".into());
        }
        for ((_, value), mark) in replace.iter_mut().zip(marks) {
            if let Some(mark) = mark {
                *value = mark;
            }
        }
        Ok(true)
    }
}

fn specialist_base(class: &str) -> Result<Option<&'static str>> {
    Ok(match class {
        "gk" | "df" | "mf" | "fw" => None,
        "cd" | "rd" | "ld" | "sw" => Some("df"),
        "cm" | "rm" | "lm" | "dm" | "am" => Some("mf"),
        "cf" | "rf" | "lf" => Some("fw"),
        _ => return Err("Unknown native learned class".into()),
    })
}

fn card_vector<'a>(cards: &'a mut Value, key: &str, bucket: usize) -> Result<&'a mut Vec<f32>> {
    if matches!(cards.member(key), None | Some(Value::Null)) {
        cards.put(key, Value::Vector(vec![0.; 4]))?;
    }
    let vector = cards.member_mut(key).unwrap().vector_mut()?;
    // insertCard preserves existing vectors; older saves can have three buckets.
    if vector.get(bucket).is_none() || vector.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native card vector".into());
    }
    Ok(vector)
}
fn clear_yellow(cards: &mut Value, bucket: usize) -> Result<()> {
    if !matches!(cards.member("card1"), None | Some(Value::Null)) {
        let vector = card_vector(cards, "card1", bucket)?;
        vector[bucket] = 0.;
        if vector.iter().fold(0_f32, |a, b| a + *b) == 0. {
            if matches!(cards, Value::Table(_)) {
                cards.put("card1", Value::Null)?;
            } else {
                cards.delete("card1")?;
            }
        }
    }
    Ok(())
}

fn backup_changed(previous: &Value, next: &Value) -> Result<bool> {
    if previous.required("link")? != next.required("link")? {
        return Ok(true);
    }
    let array = |value: &Value, key: &str| -> Result<Vec<Value>> {
        match value.required(key)? {
            Value::Object(v) => Ok(v.iter().map(|(_, v)| v.clone()).collect()),
            _ => Err(format!("Expected native backup {key} array")),
        }
    };
    let p0 = array(previous, "placement")?;
    let p1 = array(next, "placement")?;
    if p0.len() != p1.len() {
        return Ok(true);
    }
    let c0 = array(previous, "class")?;
    let c1 = array(next, "class")?;
    let r0 = array(previous, "replace")?;
    let r1 = array(next, "replace")?;
    if [c0.len(), c1.len(), r0.len(), r1.len()]
        .iter()
        .any(|n| *n != p0.len())
    {
        return Err("Invalid native backup parallel array size".into());
    }
    for i in 0..p0.len() {
        if p0[i] != p1[i] || r0[i] != r1[i] {
            return Ok(true);
        }
        // These cells are a learned class name or null. Native compare_backup
        // tests the OLD cell for emptiness before comparing the new class.
        if !matches!(c0[i], Value::Null) && c0[i] != c1[i] {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn red_card_penalty_uses_trace_not_duplicate_disabled_objects() {
        let trace = Value::Object(vec![("red".into(), Value::Number(1.))]);
        let mut c = fixture();
        let mut player = field_identity(0);
        player.card = 2;
        player.injured = true;
        c.active.push(player.clone());
        c.disabled.extend([player.clone(), player]);
        assert_eq!(
            c.active
                .iter()
                .chain(&c.disabled)
                .filter(|p| p.card == 2)
                .count(),
            3
        );
        assert_eq!(red_card_count(&trace).unwrap(), 1);
        assert_eq!(red_card_count(&Value::Object(vec![])).unwrap(), 0);
        assert!(red_card_count(&Value::Object(vec![("red".into(), Value::Number(0.5))])).is_err());
    }
    fn field_identity(manage_id: u32) -> Identity {
        Identity {
            manage_id,
            field_id: manage_id + 1,
            link_id: manage_id,
            card: 0,
            injured: false,
            energy: 54.,
            position: [8, 4],
            start_position: Some([9, 3]),
            class_exp: vec![0.; 4],
            success_count: 0.,
            fake_parameters: None,
            runtime: None,
        }
    }
    fn object(fields: &[(&str, Value)]) -> Value {
        Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }
    fn fixture() -> Capture {
        let player = |position| {
            object(&[
                ("placement", Value::Vector(position)),
                (
                    "class2",
                    object(&[
                        ("a", Value::Text("df".into())),
                        ("", Value::Text("dm".into())),
                    ]),
                ),
            ])
        };
        Capture {
            formation_context: None,
            reload: None,
            human: true,
            profile: true,
            local: true,
            automatic: false,
            top_club: false,
            limited_formation: None,
            score: 0.,
            match_id: None,
            team_fields: vec![],
            players: vec![player(vec![3., 2.]), player(vec![0., -1.]), Value::Null],
            replacement: object(&[
                ("change_left", Value::Number(3.)),
                ("required", Value::Number(0.)),
                ("link", Value::Vector(vec![])),
                (
                    "backup",
                    object(&[(
                        "",
                        object(&[
                            ("loaded", Value::Null),
                            (
                                "replace",
                                object(&[
                                    ("", Value::Null),
                                    ("", Value::Null),
                                    ("", Value::Text("preserved".into())),
                                ]),
                            ),
                        ]),
                    )]),
                ),
            ]),
            active: vec![],
            changed: vec![],
            disabled: vec![],
            statistics: None,
            nationality: None,
        }
    }
    pub(crate) fn contact_fixture() -> Capture {
        let mut c = fixture();
        c.players.truncate(2);
        for p in &mut c.players {
            p.put("energy", Value::Number(91.)).unwrap();
        }
        c.match_id = Some("premier".into());
        c.active = vec![field_identity(0), field_identity(1)];
        c.statistics = Some(Statistics {
            players: vec![],
            template: Value::Table(
                [
                    "save",
                    "capture",
                    "pass",
                    "goal",
                    "best",
                    "play",
                    "trauma",
                    "absent",
                    "card1",
                    "card2",
                    "penalti_save",
                    "penalti_goal",
                    "final_goal",
                    "hat_trick",
                    "trauma_list",
                ]
                .iter()
                .map(|k| (k.to_string(), Value::Null))
                .collect(),
            ),
            trace: object(&[]),
        });
        c
    }
    fn formation_fixture() -> Capture {
        let mut c = contact_fixture();
        c.players
            .extend([c.players[0].clone(), c.players[0].clone()]);
        for (id, player) in c.players.iter_mut().enumerate() {
            player.put("nation", Value::Text("poland".into())).unwrap();
            player.put("class", Value::Number(1.)).unwrap();
            player.put("class_star", Value::Number(1.)).unwrap();
            player
                .put(
                    "placement",
                    Value::Vector(match id {
                        0 => vec![1., 1.],
                        1 => vec![2., 2.],
                        2 => vec![6., -1.],
                        _ => vec![5., -2.],
                    }),
                )
                .unwrap();
        }
        c.set_team_field("country", Value::Text("poland".into()));
        c.set_team_field("order", Value::Vector(vec![0., 1., 2., 3.]));
        c.nationality = Some(NationalityRules {
            minimum_native: Some(2.),
            formation_enabled: None,
        });
        c
    }
    fn selection_fixture() -> Capture {
        let mut c = formation_fixture();
        c.nationality.as_mut().unwrap().minimum_native = None;
        for (i, p) in c.players.iter_mut().enumerate() {
            p.put("param", Value::Vector(vec![1., 3., 15., 5.]))
                .unwrap();
            p.put("skill", object(&[("", Value::Null), ("", Value::Null)]))
                .unwrap();
            p.put(
                "placement",
                Value::Vector(if i == 0 {
                    vec![1., 1.]
                } else {
                    vec![0., if i == 3 { -2. } else { -1. }]
                }),
            )
            .unwrap();
            p.put("class2", object(&[("a", Value::Text("df".into()))]))
                .unwrap();
        }
        c
    }
    fn auto_fixture() -> Capture {
        let mut c = selection_fixture();
        c.limited_formation = Some(false);
        c
    }
    fn auto_options() -> AutoOptions {
        AutoOptions {
            use_quota: true,
            use_energy: false,
            use_score: false,
            period: 1,
        }
    }
    #[test]
    fn automatic_replacement_spends_last_quota_on_injury_before_lower_energy_and_repairs_after_insert(
    ) {
        let mut c = auto_fixture();
        c.replacement.put("change_left", Value::Number(1.)).unwrap();
        c.players[0].put("energy", Value::Number(1.)).unwrap();
        c.players[1]
            .put("placement", Value::Vector(vec![2., 1.]))
            .unwrap();
        c.players[1].put("trauma", Value::Number(1.)).unwrap();
        let mut calls = vec![];
        let flags = c
            .auto_replacement(0., auto_options(), |state, request| {
                assert_eq!(
                    state.replacement.member("link"),
                    Some(&Value::Vector(vec![1., 2.]))
                );
                assert_eq!(state.players[2].placement()?, [2., 1.]);
                calls.push(request);
                Ok(())
            })
            .unwrap();
        assert_eq!(
            flags,
            AutoFlags {
                remove_keeper: false,
                touch_formation: true
            }
        );
        assert_eq!(
            c.replacement.member("change_left"),
            Some(&Value::Number(0.))
        );
        assert_eq!(c.replacement.member("required"), Some(&Value::Number(1.)));
        assert_eq!(
            calls,
            vec![FormationRepair {
                use_top: false,
                sticky: true,
                threshold: Some(1.2)
            }]
        );
    }
    #[test]
    fn automatic_energy_boundaries_preserve_strict_thirty_and_second_period_sixty() {
        for (energy, use_energy, replaced) in [
            (30., false, false),
            (29., false, true),
            (60., true, true),
            (61., true, false),
        ] {
            let mut c = auto_fixture();
            c.players[0].put("energy", Value::Number(energy)).unwrap();
            let mut options = auto_options();
            options.use_energy = use_energy;
            let mut calls = 0;
            c.auto_replacement(0., options, |_, _| {
                calls += 1;
                Ok(())
            })
            .unwrap();
            assert_eq!(
                c.replacement.member("change_left"),
                Some(&Value::Number(if replaced { 2. } else { 3. }))
            );
            assert_eq!(calls, usize::from(replaced));
        }
    }
    #[test]
    fn automatic_red_card_undo_runs_without_quota_and_keeps_required_counter() {
        let mut c = auto_fixture();
        c.insert_replacement(0, 1, None, false).unwrap();
        c.active[0].card = 2;
        c.players[0]
            .put(
                "card",
                object(&[("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
            )
            .unwrap();
        let mut options = auto_options();
        options.use_quota = false;
        let flags = c
            .auto_replacement(0., options, |_, _| panic!("quota disabled: no repair"))
            .unwrap();
        assert!(flags.touch_formation);
        assert_eq!(c.replacement.member("link"), Some(&Value::Vector(vec![])));
        assert_eq!(
            c.replacement.member("change_left"),
            Some(&Value::Number(3.))
        );
        assert_eq!(c.replacement.member("required"), Some(&Value::Number(1.)));
        assert_eq!(c.players[0].placement().unwrap(), [0., -1.]);
    }
    #[test]
    fn banned_keeper_is_replaced_by_field_exchange_without_spending_bench_quota() {
        let mut c = auto_fixture();
        c.players[0]
            .put("placement", Value::Vector(vec![3., 0.]))
            .unwrap();
        c.players[0].put("class", Value::Number(0.)).unwrap();
        c.players[0]
            .put("class2", object(&[("a", Value::Text("gk".into()))]))
            .unwrap();
        c.players[0]
            .put(
                "card",
                object(&[("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
            )
            .unwrap();
        c.players[1]
            .put("placement", Value::Vector(vec![2., 3.]))
            .unwrap();
        let mut calls = 0;
        let flags = c
            .auto_replacement(0., auto_options(), |_, _| {
                calls += 1;
                Ok(())
            })
            .unwrap();
        assert!(flags.remove_keeper && flags.touch_formation);
        assert_eq!(calls, 1);
        assert_eq!(c.players[1].placement().unwrap(), [3., 0.]);
        assert_eq!(c.players[0].placement().unwrap(), [0., -1.]);
        assert_eq!(
            c.replacement.member("change_left"),
            Some(&Value::Number(3.))
        );
        assert_eq!(c.replacement.member("link"), Some(&Value::Vector(vec![])));
    }
    #[test]
    fn limited_formation_overrides_touch_and_score_selects_top_sticky_and_threshold_arguments() {
        let mut c = auto_fixture();
        c.limited_formation = Some(true);
        c.players[0].put("energy", Value::Number(29.)).unwrap();
        let flags = c
            .auto_replacement(0., auto_options(), |_, _| {
                panic!("limited formation suppresses repair without score mode")
            })
            .unwrap();
        assert!(!flags.touch_formation);
        assert_eq!(
            c.replacement.member("change_left"),
            Some(&Value::Number(2.))
        );
        for (diff, top, profile, period, expected) in [
            (2., false, true, 1, None),
            (
                0.,
                false,
                true,
                1,
                Some(FormationRepair {
                    use_top: false,
                    sticky: true,
                    threshold: Some(1.2),
                }),
            ),
            (
                -2.,
                false,
                true,
                1,
                Some(FormationRepair {
                    use_top: true,
                    sticky: true,
                    threshold: Some(1.2),
                }),
            ),
            (
                2.,
                true,
                false,
                2,
                Some(FormationRepair {
                    use_top: true,
                    sticky: false,
                    threshold: None,
                }),
            ),
        ] {
            let mut c = auto_fixture();
            c.limited_formation = Some(true);
            c.score = 10. + diff;
            c.top_club = top;
            c.profile = profile;
            let mut options = auto_options();
            options.use_score = true;
            options.period = period;
            let mut actual = None;
            c.auto_replacement(10., options, |_, r| {
                actual = Some(r);
                Ok(())
            })
            .unwrap();
            assert_eq!(actual, expected);
        }
    }
    #[test]
    fn failed_native_formation_callback_rolls_back_all_automatic_replacements() {
        let mut c = auto_fixture();
        c.players[0].put("energy", Value::Number(29.)).unwrap();
        let before = serde_json::to_value(&c).unwrap();
        assert!(c
            .auto_replacement(0., auto_options(), |state, _| {
                assert_eq!(
                    state.replacement.member("change_left"),
                    Some(&Value::Number(2.))
                );
                Err("formation engine unavailable".into())
            })
            .is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn replacement_scoring_selects_learned_role_with_stable_ties_without_energy_weight() {
        let mut c = selection_fixture();
        c.players[1]
            .put(
                "class2",
                object(&[
                    ("a", Value::Text("dm".into())),
                    ("", Value::Text("cd".into())),
                ]),
            )
            .unwrap();
        c.players[1].put("energy", Value::Number(0.)).unwrap();
        c.players[2]
            .put("param", Value::Vector(vec![1., 1., 5., 1.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap(),
            Some(Replacement {
                index: 1,
                class: Some("cd".into()),
                score: 35.
            })
        );
        c.players[2]
            .put("param", Value::Vector(vec![1., 1., 6., 1.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            2
        );
    }
    #[test]
    fn defensive_midfield_replacement_uses_defence_then_other_midfield_uses_passing() {
        let mut c = selection_fixture();
        c.players[0].put("class", Value::Number(2.)).unwrap();
        c.players[0]
            .put("class2", object(&[("a", Value::Text("dm".into()))]))
            .unwrap();
        c.players[1]
            .put("class2", object(&[("a", Value::Text("cm".into()))]))
            .unwrap();
        c.players[1]
            .put("param", Value::Vector(vec![1., 100., 12., 1.]))
            .unwrap();
        c.players[2]
            .put("param", Value::Vector(vec![1., 200., 1., 1.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            1
        );
        c.players[0]
            .put("class2", object(&[("a", Value::Text("cm".into()))]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            2
        );
    }
    #[test]
    fn replacement_filters_reserves_field_mode_key_presence_and_domestic_quota() {
        let mut c = selection_fixture();
        c.players[3]
            .put("param", Value::Vector(vec![1., 1., 99., 1.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            1
        );
        assert_eq!(
            c.find_replacement(0, false, true).unwrap().unwrap().index,
            3
        );
        c.players[1]
            .put("placement", Value::Vector(vec![2., 1.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, true, false).unwrap().unwrap().index,
            1
        );
        c.players[1].put("replace", Value::Null).unwrap();
        assert!(
            c.find_replacement(0, true, false).unwrap().is_none(),
            "any replace key excludes, even null"
        );
        c.players[1].delete("replace").unwrap();
        c.players[1]
            .put("placement", Value::Vector(vec![0., -1.]))
            .unwrap();
        c.players[2]
            .put("nation", Value::Text("france".into()))
            .unwrap();
        c.players[2]
            .put("param", Value::Vector(vec![1., 1., 999., 1.]))
            .unwrap();
        c.nationality.as_mut().unwrap().minimum_native = Some(1.);
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            1
        );
        c.nationality.as_mut().unwrap().minimum_native = None;
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            2
        );
    }
    #[test]
    fn keeper_evaluation_preserves_field_switch_strict_threshold_skill_bonus_and_no_energy_weight()
    {
        let mut c = selection_fixture();
        for i in 0..3 {
            c.players[i].put("class", Value::Number(0.)).unwrap();
            c.players[i].put("class_star", Value::Number(2.)).unwrap();
            c.players[i]
                .put("class2", object(&[("a", Value::Text("gk".into()))]))
                .unwrap();
        }
        c.players[0]
            .put("placement", Value::Vector(vec![3., 0.]))
            .unwrap();
        c.players[0]
            .put("param", Value::Vector(vec![1., 1., 10., 1.]))
            .unwrap();
        c.players[1]
            .put("placement", Value::Vector(vec![3., 2.]))
            .unwrap();
        c.players[1]
            .put("param", Value::Vector(vec![1., 1., 12., 1.]))
            .unwrap();
        let field = c.evaluate_keeper(true, false).unwrap();
        assert_eq!(field.order, vec![1, 0]);
        assert_eq!(field.advise, None, "equal to120% is not enough");
        c.players[1]
            .put(
                "skill",
                object(&[(
                    "",
                    object(&[
                        ("id", Value::Text("skill_reaction".into())),
                        ("level", Value::Number(1.)),
                    ]),
                )]),
            )
            .unwrap();
        assert_eq!(c.evaluate_keeper(true, false).unwrap().advise, Some(1));
        c.players[2].put("energy", Value::Number(0.)).unwrap();
        c.players[2].put("class_star", Value::Number(1.)).unwrap();
        c.players[2]
            .put("param", Value::Vector(vec![1., 1., 100., 1.]))
            .unwrap();
        let bench = c.evaluate_keeper(false, false).unwrap();
        assert_eq!(bench.order, vec![2]);
        assert_eq!(bench.scores, vec![100_f32 * 1.1_f32]);
        c.nationality = None;
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().index,
            2,
            "keeper fast path precedes nationality restriction lookup"
        );
    }
    #[test]
    fn basic_keeper_outfield_penalty_uses_literal_native_placement_and_zero_score_floor() {
        let mut c = selection_fixture();
        for i in 1..3 {
            c.players[i].delete("class2").unwrap();
            c.players[i]
                .put("param", Value::Vector(vec![0.; 4]))
                .unwrap();
            c.players[i].put("class", Value::Number(0.)).unwrap();
        }
        c.players[1]
            .put("param", Value::Vector(vec![0., 0., 100., 0.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().score,
            100_f32 * 0.15_f32
        );
        c.players[0]
            .put("placement", Value::Vector(vec![0., 3.]))
            .unwrap();
        assert_eq!(
            c.find_replacement(0, false, false).unwrap().unwrap().score,
            100.
        );
        c.players[1]
            .put("param", Value::Vector(vec![0.; 4]))
            .unwrap();
        assert!(c.find_replacement(0, false, false).unwrap().is_none());
    }
    #[test]
    fn manual_bench_substitution_checks_eligibility_and_stages_atomically() {
        let c = formation_fixture();
        assert!(c.can_manual_substitute(0, 2).unwrap());
        for pair in [(0, 3), (0, 1), (2, 0), (0, 0)] {
            assert!(!c.can_manual_substitute(pair.0, pair.1).unwrap());
        }
        for (id, key, value) in [
            (2, "trauma", Value::Number(1.)),
            (2, "replace", Value::Text("del".into())),
            (0, "replace", Value::Text("del_pending".into())),
            (
                2,
                "card",
                object(&[("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
            ),
            (
                0,
                "card",
                object(&[("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
            ),
        ] {
            let mut x = c.clone();
            x.players[id].put(key, value).unwrap();
            let before = serde_json::to_value(&x).unwrap();
            assert!(!x.can_manual_substitute(0, 2).unwrap(), "{id} {key}");
            assert!(x.stage_manual_substitution(0, 2).is_err());
            assert_eq!(serde_json::to_value(&x).unwrap(), before);
        }
        let mut x = c.clone();
        x.replacement.put("change_left", Value::Number(0.)).unwrap();
        assert!(!x.can_manual_substitute(0, 2).unwrap());
        let mut x = c.clone();
        x.players[0].put("trauma", Value::Number(1.)).unwrap();
        assert!(x.can_manual_substitute(0, 2).unwrap());
        x.stage_manual_substitution(0, 2).unwrap();
        assert_eq!(x.players[0].placement().unwrap(), [6., -1.]);
        assert_eq!(x.players[2].placement().unwrap(), [1., 1.]);
        assert_eq!(
            x.players[2].member("replace").and_then(Value::text),
            Some("add_pending")
        );
        assert_eq!(
            x.replacement
                .required("change_left")
                .unwrap()
                .number()
                .unwrap(),
            2.
        );
        assert!(!x.can_manual_substitute(1, 2).unwrap());
    }
    #[test]
    fn manager_stages_multiple_changes_then_publishes_one_backup_index_without_loading() {
        let mut c = formation_fixture();
        c.players[3]
            .put("placement", Value::Vector(vec![5., -1.]))
            .unwrap();
        c.replacement.put("backup", Value::Object(vec![])).unwrap();
        c.replacement.put("loaded", Value::Number(0.)).unwrap();
        c.save_replacement_backup(0.).unwrap();
        let active = serde_json::to_value(&c.active).unwrap();
        let changed = serde_json::to_value(&c.changed).unwrap();
        c.stage_manual_substitution(0, 2).unwrap();
        c.stage_manual_substitution(1, 3).unwrap();
        assert_eq!(
            c.replacement
                .required("required")
                .unwrap()
                .number()
                .unwrap(),
            0.
        );
        assert_eq!(
            c.replacement.required("loaded").unwrap().number().unwrap(),
            0.
        );
        assert_eq!(
            c.replacement
                .required("change_left")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
        c.confirm_manual_substitutions(0.25).unwrap();
        assert_eq!(
            c.replacement
                .required("required")
                .unwrap()
                .number()
                .unwrap(),
            1.,
            "Required is a backup index, not a substitution count"
        );
        assert_eq!(
            c.replacement.required("loaded").unwrap().number().unwrap(),
            0.
        );
        assert_eq!(serde_json::to_value(&c.active).unwrap(), active);
        assert_eq!(serde_json::to_value(&c.changed).unwrap(), changed);
        let Value::Object(backups) = c.replacement.required("backup").unwrap() else {
            panic!()
        };
        assert_eq!(backups.len(), 2);
        assert_eq!(
            backups[1].1.required("saved").unwrap().number().unwrap(),
            0.25
        );
        assert_eq!(backups[1].1.required("loaded").unwrap(), &Value::Null);
        c.confirm_manual_substitutions(0.5).unwrap();
        let Value::Object(backups) = c.replacement.required("backup").unwrap() else {
            panic!()
        };
        assert_eq!(backups.len(), 2, "Unchanged close must not create a backup");
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.confirm_manual_substitutions(f32::NAN).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn manual_domestic_quota_counts_injured_field_players_unlike_automatic_repair() {
        let mut c = formation_fixture();
        c.players[2]
            .put("nation", Value::Text("other".into()))
            .unwrap();
        assert!(!c.can_manual_substitute(0, 2).unwrap());
        c.nationality.as_mut().unwrap().minimum_native = Some(1.);
        c.players[1].put("trauma", Value::Number(1.)).unwrap();
        assert!(c.can_manual_substitute(0, 2).unwrap());
        assert!(!c.allows_foreign_replacement(Some(0)).unwrap());
        c.nationality.as_mut().unwrap().minimum_native = None;
        assert!(c.can_manual_substitute(0, 2).unwrap());
        c.nationality = None;
        assert!(c.can_manual_substitute(0, 2).is_err());
    }
    #[test]
    fn domestic_quota_counts_only_eligible_field_players_and_subtracts_destination() {
        let mut c = formation_fixture();
        assert!(c.allows_foreign_replacement(None).unwrap());
        assert!(!c.allows_foreign_replacement(Some(0)).unwrap());
        c.players[0].put("trauma", Value::Number(1.)).unwrap();
        c.nationality.as_mut().unwrap().minimum_native = Some(1.);
        assert!(c.allows_foreign_replacement(None).unwrap());
        assert!(
            !c.allows_foreign_replacement(Some(0)).unwrap(),
            "native subtracts the injured domestic destination even though excluded from count"
        );
        c.players[1]
            .put(
                "card",
                object(&[("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
            )
            .unwrap();
        assert!(!c.allows_foreign_replacement(None).unwrap());
        c.nationality.as_mut().unwrap().minimum_native = None;
        assert!(c.allows_foreign_replacement(Some(0)).unwrap());
    }
    #[test]
    fn formation_recovery_retains_injured_domestic_slot_until_no_legal_native_bench_exists() {
        let mut c = formation_fixture();
        c.players[0].put("trauma", Value::Number(1.)).unwrap();
        assert_eq!(c.native_substitutes().unwrap(), 1);
        c.recover_placement().unwrap();
        assert_eq!(c.players[0].placement().unwrap(), [1., 1.]);
        assert_eq!(
            c.players[2].placement().unwrap(),
            [0., -1.],
            "existing bench rows reset their lateral coordinate"
        );
        assert_eq!(c.players[3].placement().unwrap(), [5., -2.]);
        c.players[2]
            .put("replace", Value::Text("add_pending".into()))
            .unwrap();
        assert_eq!(c.native_substitutes().unwrap(), 0);
        c.recover_placement().unwrap();
        assert_eq!(c.players[0].placement().unwrap(), [0., -1.]);
    }
    #[test]
    fn formation_recovery_benches_banned_players_but_does_not_invent_foreign_injury_rule() {
        let mut c = formation_fixture();
        c.players[0]
            .put("nation", Value::Text("france".into()))
            .unwrap();
        c.players[0].put("trauma", Value::Number(1.)).unwrap();
        c.players[1]
            .put(
                "card",
                object(&[("recover", Value::Vector(vec![1., 0., 0., 0.]))]),
            )
            .unwrap();
        c.recover_placement().unwrap();
        assert_eq!(c.players[0].placement().unwrap(), [1., 1.]);
        assert_eq!(c.players[1].placement().unwrap(), [0., -1.]);
    }
    #[test]
    fn whole_squad_order_uses_native_bench_class_keys_and_campaign_tie_order() {
        let mut c = formation_fixture();
        c.players.resize(7, c.players[0].clone());
        let placements = [
            [3., 0.],
            [2., 2.],
            [6., -1.],
            [5., -1.],
            [0., -2.],
            [1., -1.],
            [1., 2.],
        ];
        for (p, position) in c.players.iter_mut().zip(placements) {
            p.put("placement", Value::Vector(position.to_vec()))
                .unwrap();
            p.put("class", Value::Number(2.)).unwrap();
        }
        c.players[2].put("class_star", Value::Number(0.)).unwrap();
        c.players[4].put("class", Value::Number(0.)).unwrap();
        c.set_team_field("order", Value::Vector(vec![6., 5., 4., 3., 2., 1., 0.]));
        c.update_order().unwrap();
        assert_eq!(
            c.team_fields.iter().find(|(k, _)| k == "order").unwrap().1,
            Value::Vector(vec![0., 6., 1., 3., 5., 2., 4.])
        );
    }
    #[test]
    fn force_recovery_failure_rolls_back_preceding_native_energy_and_xp_save() {
        let mut c = contact_fixture();
        c.active[0].class_exp = vec![3.; 4];
        let before = serde_json::to_value(&c).unwrap();
        assert!(
            c.save_team(true).is_err(),
            "missing formation metadata must not leave a partial save"
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        c.save_team(false).unwrap();
        assert_eq!(c.players[0].member("energy"), Some(&Value::Number(54.)));
        assert_eq!(c.active[0].class_exp, vec![0.; 4]);
    }
    #[test]
    fn in_match_card_writes_campaign_vectors_runtime_flags_and_typed_statistics() {
        let mut c = contact_fixture();
        c.profile = false;
        c.insert_card(1, 1, 0.).unwrap();
        let cards = c.players[0].required("card").unwrap();
        assert_eq!(
            cards.member("card1"),
            Some(&Value::Vector(vec![-5., 0., 0., 0.]))
        );
        assert!(matches!(cards, Value::Table(fields) if fields.len() == 4));
        assert_eq!(cards.member("recover"), Some(&Value::Null));
        assert_eq!(c.active[0].card, 1);
        assert_eq!(
            c.statistics.as_ref().unwrap().players[0].member("card1"),
            Some(&Value::Number(1.))
        );
        assert!(
            c.team_fields.iter().all(|(key, _)| key != "check_squad"),
            "native first yellow without recovery skips the squad-check branch"
        );
        c.insert_card(1, 2, 3.).unwrap();
        let cards = c.players[0].required("card").unwrap();
        assert_eq!(cards.member("card1"), Some(&Value::Null));
        assert_eq!(
            cards.member("card2"),
            Some(&Value::Vector(vec![5., 0., 0., 0.]))
        );
        assert_eq!(
            cards.member("recover"),
            Some(&Value::Vector(vec![-3., 0., 0., 0.]))
        );
        assert_eq!(c.active[0].card, 2);
        assert_eq!(
            c.team_fields.last(),
            Some(&("check_squad".into(), Value::Number(1.)))
        );
        let stats = c.statistics.as_ref().unwrap();
        assert_eq!(stats.trace.member("yellow"), Some(&Value::Number(1.)));
        assert_eq!(stats.trace.member("red"), Some(&Value::Number(1.)));
        assert_eq!(stats.players[0].member("card2"), Some(&Value::Number(1.)));
        assert_eq!(stats.players[0].member("goal"), Some(&Value::Null));
        assert!(card_status(&c.players[0], "premier").unwrap().banned);
    }
    #[test]
    fn accumulated_yellows_share_buckets_and_preserve_longer_deferred_recovery() {
        let mut c = contact_fixture();
        c.match_id = Some("amateur".into());
        c.insert_card(1, 1, 0.).unwrap();
        c.match_id = Some("premier".into());
        c.insert_card(1, 1, 9.).unwrap();
        let cards = c.players[0].required("card").unwrap();
        assert_eq!(cards.member("card1"), Some(&Value::Null));
        assert_eq!(
            cards.member("card1_x2"),
            Some(&Value::Vector(vec![5., 0., 0., 0.]))
        );
        assert_eq!(
            cards.member("recover"),
            Some(&Value::Vector(vec![-1., 0., 0., 0.]))
        );
        assert_eq!(
            c.active[0].card, 1,
            "accumulated match yellows do not invent a field red"
        );
        assert!(!card_status(&c.players[0], "premier").unwrap().banned);
        c.players[0]
            .member_mut("card")
            .unwrap()
            .put("recover", Value::Vector(vec![-4., 0., 0., 0.]))
            .unwrap();
        c.insert_card(1, 2, 3.).unwrap();
        assert_eq!(
            c.players[0].required("card").unwrap().member("recover"),
            Some(&Value::Vector(vec![-4., 0., 0., 0.]))
        );
        c.match_id = Some("main_cup".into());
        c.insert_card(1, 1, 0.).unwrap();
        assert_eq!(
            c.players[0].required("card").unwrap().member("card1"),
            Some(&Value::Vector(vec![0., 0., -8., 0.]))
        );
    }
    #[test]
    fn injury_writes_campaign_energy_without_changing_field_energy_and_uses_base_absence_days() {
        for profile in [false, true] {
            let mut c = contact_fixture();
            c.profile = profile;
            c.insert_injury(1, if profile { 9. } else { 16. }, 9., Some(60.))
                .unwrap();
            assert!(c.active[0].injured);
            assert_eq!(c.active[0].energy, 54.);
            assert_eq!(c.players[0].member("energy"), Some(&Value::Number(60.)));
            assert_eq!(
                c.players[0].member("trauma_recover"),
                Some(&Value::Number(if profile { 9. } else { 16. }))
            );
            let stats = c.statistics.as_ref().unwrap();
            assert_eq!(stats.players[0].member("absent"), Some(&Value::Number(9.)));
            assert_eq!(stats.players[0].member("trauma"), Some(&Value::Number(1.)));
            assert_eq!(
                stats.players[0].member("trauma_list"),
                Some(&if profile {
                    Value::Number(9.)
                } else {
                    Value::Null
                })
            );
            assert_eq!(stats.trace.member("trauma"), Some(&Value::Number(1.)));
            c.save_field_state().unwrap();
            assert_eq!(c.players[0].member("energy"), Some(&Value::Number(60.)));
        }
        let mut c = contact_fixture();
        c.insert_injury(1, 9., 9., None).unwrap();
        assert_eq!(
            c.players[0].member("energy"),
            Some(&Value::Number(91.)),
            "instant-energy campaign skips the injury reset"
        );
    }
    #[test]
    fn card_updates_preserve_existing_three_bucket_campaign_vectors() {
        let mut c = contact_fixture();
        c.match_id = Some("amateur".into());
        c.players[0].put("card", object(&[("card1", Value::Vector(vec![5., 0., 9.]))])).unwrap();
        c.insert_card(1, 1, 0.).unwrap();
        let cards = c.players[0].required("card").unwrap();
        assert_eq!(cards.required("card1").unwrap(), &Value::Vector(vec![0., 0., 9.]));
        assert_eq!(cards.required("card1_x2").unwrap(), &Value::Vector(vec![1., 0., 0., 0.]));
        assert_eq!(cards.required("recover").unwrap(), &Value::Vector(vec![-1., 0., 0., 0.]));
        // Unsupported missing international buckets still fail transactionally.
        c.match_id = Some("world_qual".into());
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.insert_card(1, 1, 0.).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }

    #[test]
    fn malformed_contact_support_rolls_back_stats_campaign_and_runtime_changes() {
        let mut c = contact_fixture();
        c.players[0]
            .put("card", object(&[("card1", Value::Vector(vec![]))]))
            .unwrap();
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.insert_card(1, 1, 0.).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        c.statistics = None;
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.insert_injury(1, 9., 9., Some(60.)).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn replacement_undo_preserves_native_required_and_selected_class() {
        let mut c = fixture();
        c.insert_replacement(0, 1, Some("dm"), false).unwrap();
        assert_eq!(
            c.players[1].member("placement"),
            Some(&Value::Vector(vec![3., 2.]))
        );
        assert_eq!(
            c.players[1].required("class2").unwrap().member("a"),
            Some(&Value::Text("dm".into()))
        );
        assert_eq!(
            c.replacement.member("change_left"),
            Some(&Value::Number(2.))
        );
        // Undo searches links backwards and accepts either endpoint ordering.
        c.replacement
            .put("link", Value::Vector(vec![0., 2., 1., 0.]))
            .unwrap();
        assert!(c.undo_pending_outgoing(0).unwrap());
        assert_eq!(
            c.replacement.member("link"),
            Some(&Value::Vector(vec![0., 2.]))
        );
        assert_eq!(
            c.replacement.member("change_left"),
            Some(&Value::Number(3.))
        );
        assert_eq!(c.replacement.member("required"), Some(&Value::Number(1.)));
        assert_eq!(
            c.players[1].required("class2").unwrap().member("a"),
            Some(&Value::Text("dm".into()))
        );
        assert_eq!(
            c.players[0].member("placement"),
            Some(&Value::Vector(vec![3., 2.]))
        );
        assert!(c.players[0].member("replace").is_none());
        assert!(!c.undo_pending_outgoing(0).unwrap());
    }
    #[test]
    fn field_exchange_changes_class_and_placement_without_substitution() {
        let mut c = fixture();
        let original = c.replacement.clone();
        c.insert_replacement(0, 1, Some("dm"), true).unwrap();
        assert_eq!(c.replacement, original);
        assert!(c.players.iter().all(|p| p.member("replace").is_none()));
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.insert_replacement(0, 1, Some("gk"), false).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn finalization_at_zero_is_idempotent_and_skips_null_players() {
        let mut c = fixture();
        c.insert_replacement(0, 1, None, false).unwrap();
        assert!(c.finalize_pending(0.).unwrap());
        assert_eq!(
            c.players[0].member("replace"),
            Some(&Value::Text("del".into()))
        );
        assert!(c.players[1].member("replace").is_none());
        let Value::Object(backups) = c.replacement.required("backup").unwrap() else {
            panic!()
        };
        let Value::Object(marks) = backups[0].1.required("replace").unwrap() else {
            panic!()
        };
        assert_eq!(
            marks.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
            vec![
                Value::Text("del".into()),
                Value::Number(0.), // native getValue after deleting add_pending
                Value::Text("preserved".into())
            ]
        );
        let before = serde_json::to_value(&c).unwrap();
        assert!(!c.finalize_pending(0.5).unwrap());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn replacement_time_uses_native_float_operations_and_caps_at_full_time() {
        let duration = 13.123456_f32;
        let base = 43.000004_f32;
        let expected = (duration + base) / (43_f32 * 2.);
        assert_eq!(
            time_position(duration, base, 43.).unwrap().to_bits(),
            expected.to_bits()
        );
        assert_eq!(time_position(90., 0., 43.).unwrap(), 1.);
        assert!(time_position(0., 0., 0.).is_err());
    }
    #[test]
    fn backup_deduplicates_time_and_quota_but_tracks_pending_and_loaded_markers() {
        let mut c = fixture();
        c.replacement.put("backup", Value::Object(vec![])).unwrap();
        assert!(c.save_replacement_backup(0.).unwrap());
        c.replacement.put("change_left", Value::Number(2.)).unwrap();
        assert!(!c.save_replacement_backup(0.25).unwrap());
        c.insert_replacement(0, 1, Some("dm"), false).unwrap();
        assert!(c.save_replacement_backup(0.5).unwrap());
        assert!(!c.save_replacement_backup(0.6).unwrap());
        assert!(c.finalize_pending(0.75).unwrap());
        // Finalization updates the last backup's markers too: no duplicate.
        assert!(!c.save_replacement_backup(0.8).unwrap());
        let Value::Object(backups) = c.replacement.required("backup").unwrap() else {
            panic!()
        };
        assert_eq!(backups.len(), 2);
        assert_eq!(backups[1].1.member("saved"), Some(&Value::Number(0.5)));
        assert_eq!(backups[1].1.member("loaded"), Some(&Value::Number(0.75)));
        assert_eq!(backups[1].1.member("change_left"), Some(&Value::Number(1.)));
    }
    #[test]
    fn native_backup_class_comparison_is_asymmetric_and_append_is_transactional() {
        let mut c = fixture();
        c.replacement.put("backup", Value::Object(vec![])).unwrap();
        c.players[0].delete("class2").unwrap();
        assert!(c.save_replacement_backup(0.).unwrap());
        c.players[0]
            .put("class2", object(&[("a", Value::Text("df".into()))]))
            .unwrap();
        // Native comparison ignores a new class when the OLD cell was null.
        assert!(!c.save_replacement_backup(0.1).unwrap());
        c.players[1]
            .member_mut("class2")
            .unwrap()
            .put("a", Value::Text("dm".into()))
            .unwrap();
        assert!(c.save_replacement_backup(0.2).unwrap());
        c.players[1]
            .member_mut("class2")
            .unwrap()
            .delete("a")
            .unwrap();
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.save_replacement_backup(0.3).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn replacement_predecessor_follows_reverse_links_and_preserves_stable_identity() {
        let mut c = fixture();
        c.players.extend([Value::Null, Value::Null]);
        let identity = |manage_id, field_id, link_id| Identity {
            manage_id,
            field_id,
            link_id,
            card: 0,
            injured: false,
            energy: 54.,
            position: [8, 4],
            start_position: Some([9, 3]),
            class_exp: vec![0.; 4],
            success_count: 0.,
            fake_parameters: None,
            runtime: None,
        };
        c.active.push(identity(0, 7, 93));
        c.changed.push(identity(0, 2, 42));
        c.changed.push(identity(4, 5, 27));
        c.replacement
            .put("link", Value::Vector(vec![0., 1., 1., 2.]))
            .unwrap();
        let original = c.replacement_predecessor(2).unwrap().unwrap();
        assert_eq!(
            (original.manage_id, original.field_id, original.link_id),
            (0, 7, 93)
        );
        assert_eq!(original.position, [8, 4]);
        assert!(c.replacement_predecessor(3).unwrap().is_none());
        c.replacement
            .put("link", Value::Vector(vec![2., 4.]))
            .unwrap();
        assert_eq!(c.replacement_predecessor(2).unwrap().unwrap().link_id, 27);
        c.replacement.put("link", Value::Vector(vec![0.])).unwrap();
        assert!(c.replacement_predecessor(2).is_err());
    }
    #[test]
    fn save_field_state_preserves_injury_energy_accumulates_xp_and_clears_once() {
        let mut c = fixture();
        for p in &mut c.players[..2] {
            p.put("energy", Value::Number(91.)).unwrap();
            p.put("class_exp", Value::Vector(vec![99.; 4])).unwrap();
        }
        c.players[0]
            .put("class_exp2", Value::Vector(vec![0.1, 10., 0., 0.]))
            .unwrap();
        let mut healthy = field_identity(0);
        healthy.class_exp = vec![0.2, 2., 3., 4.];
        let mut injured = field_identity(1);
        injured.injured = true;
        injured.energy = 60.;
        injured.class_exp = vec![1., 2., 3., 4.];
        c.active = vec![healthy, injured];
        for man in &mut c.active {
            man.runtime = Some(Runtime {
                values: object(&[("class_exp", Value::Vector(man.class_exp.clone()))]).into(),
                patches: vec![],
                nation_definition: None,
            });
        }
        // changed_list entries are not saved by the native active-list loop.
        let mut historical = field_identity(0);
        historical.energy = 1.;
        historical.class_exp = vec![100.; 4];
        c.changed.push(historical);
        c.save_field_state().unwrap();
        assert_eq!(c.players[0].member("energy"), Some(&Value::Number(54.)));
        assert_eq!(c.players[1].member("energy"), Some(&Value::Number(91.)));
        assert_eq!(
            c.players[0].member("class_exp2"),
            Some(&Value::Vector(vec![0.1_f32 + 0.2_f32, 12., 3., 4.]))
        );
        assert_eq!(
            c.players[1].member("class_exp2"),
            Some(&Value::Vector(vec![1., 2., 3., 4.]))
        );
        assert_eq!(
            c.players[0].member("class_exp"),
            Some(&Value::Vector(vec![99.; 4]))
        );
        assert!(c.active.iter().all(|p| p.class_exp == vec![0.; 4]));
        assert!(c
            .active
            .iter()
            .all(|p| p.runtime.as_ref().unwrap().values.member("class_exp")
                == Some(&Value::Vector(vec![0.; 4]))));
        assert_eq!(c.changed[0].class_exp, vec![100.; 4]);
        let saved = c.players.clone();
        c.save_field_state().unwrap();
        assert_eq!(
            c.players, saved,
            "a second save does not duplicate positional XP"
        );
    }
    #[test]
    fn save_field_state_handles_temporary_parameters_and_no_campaign_xp() {
        let mut c = fixture();
        let attributes = vec![0.12345679_f32, 0.07, 1.9999999, 0.01];
        c.players[0]
            .put("param_f", Value::Vector(vec![0.; 5]))
            .unwrap();
        c.players[0].put("genius_f", Value::Number(0.)).unwrap();
        let mut man = field_identity(0);
        man.class_exp = vec![8.; 4];
        man.fake_parameters = Some(FakeParameters {
            attributes: attributes.clone(),
            giftedness: 3.,
        });
        c.active.push(man);
        c.save_field_state().unwrap();
        let Value::Vector(saved) = c.players[0].required("param_f").unwrap() else {
            panic!()
        };
        assert_eq!(
            saved
                .iter()
                .take(4)
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
            attributes
                .iter()
                .map(|v| (*v * 100.).to_bits())
                .collect::<Vec<_>>()
        );
        assert_eq!(saved[4], 0.);
        assert_eq!(c.players[0].member("genius_f"), Some(&Value::Number(3.)));
        assert!(c.players[0].member("class_exp2").is_none());
        assert_eq!(c.active[0].class_exp, vec![0.; 4]);
        // The native code only updates overrides already present on the player.
        c.players[0].delete("param_f").unwrap();
        c.players[0].delete("genius_f").unwrap();
        c.save_field_state().unwrap();
        assert!(c.players[0].member("param_f").is_none());
        assert!(c.players[0].member("genius_f").is_none());
    }
    #[test]
    fn save_field_state_rolls_back_campaign_xp_when_retained_runtime_is_invalid() {
        let mut c = fixture();
        c.players[0]
            .put("class_exp", Value::Vector(vec![0.; 4]))
            .unwrap();
        let mut man = field_identity(0);
        man.class_exp = vec![1.; 4];
        man.runtime = Some(Runtime {
            values: Value::Null.into(),
            patches: vec![],
            nation_definition: None,
        });
        c.active.push(man);
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.save_field_state().is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn temporary_base_parameters_decode_named_native_object_in_member_order() {
        let fake = FakeParameters::from_native(
            object(&[
                ("prec", Value::Number(0.1_f32 as f64)),
                ("pass", Value::Number(0.2_f32 as f64)),
                ("atak", Value::Number(0.3_f32 as f64)),
                ("cont", Value::Number(0.4_f32 as f64)),
            ]),
            3.,
        )
        .unwrap();
        assert_eq!(fake.attributes, vec![0.1, 0.2, 0.3, 0.4]);
        assert!(FakeParameters::from_native(
            object(&[("prec", Value::Text("invalid".into()))]),
            3.
        )
        .is_err());
        assert!(FakeParameters::from_native(Value::Vector(vec![0.; 5]), 3.).is_err());
    }
    #[test]
    fn failed_campaign_save_rolls_back_all_prior_energy_and_xp_changes() {
        let mut c = fixture();
        c.active = vec![field_identity(0), field_identity(1)];
        c.players[1]
            .put("class_exp", Value::Vector(vec![0.; 4]))
            .unwrap();
        c.players[1]
            .put("class_exp2", Value::Vector(vec![0.; 3]))
            .unwrap();
        let before = serde_json::to_value(&c).unwrap();
        assert!(c.save_field_state().is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn replacement_required_checks_counters_and_only_current_field_players() {
        let mut c = fixture();
        c.replacement.put("loaded", Value::Number(0.)).unwrap();
        let mut historical = field_identity(0);
        historical.card = 2;
        historical.injured = true;
        c.changed.push(historical.clone());
        c.disabled.push(historical);
        assert!(!c.changes_required().unwrap());
        c.replacement.put("required", Value::Number(1.)).unwrap();
        assert!(c.changes_required().unwrap());
        c.replacement.put("loaded", Value::Number(1.)).unwrap();
        let mut man = field_identity(0);
        man.card = 1;
        c.active.push(man);
        assert!(!c.changes_required().unwrap());
        c.active[0].card = 2;
        assert!(c.changes_required().unwrap());
        c.active[0].card = 0;
        c.active[0].injured = true;
        assert!(c.changes_required().unwrap());
    }
    #[test]
    fn native_card_null_members_are_empty_not_invalid_vectors() {
        let player = object(&[(
            "card",
            Value::Table(vec![
                ("card1".into(), Value::Vector(vec![1., 0., 0., 0.])),
                ("card1_x2".into(), Value::Null),
                ("card2".into(), Value::Null),
                ("recover".into(), Value::Null),
            ]),
        )]);
        let status = card_status(&player, "premier").unwrap();
        assert_eq!(status.yellow, 1.);
        assert!(!status.banned);
        assert_eq!(status.red, 0.);
        assert_eq!(status.recovery, 0.);
    }
    #[test]
    fn suspension_eligibility_distinguishes_active_and_deferred_recovery() {
        let mut player = object(&[
            (
                "card",
                object(&[
                    ("card1", Value::Vector(vec![-5., 6., 8., 11.])),
                    ("card1_x2", Value::Vector(vec![5., 0., 0., 0.])),
                    ("recover", Value::Vector(vec![-2., 1., 0., 0.])),
                ]),
            ),
            (
                "card_backup",
                object(&[("card1", Value::Vector(vec![5., 0., 0., 0.]))]),
            ),
        ]);
        let league = card_status(&player, "premier").unwrap();
        assert_eq!(
            league,
            CardStatus {
                yellow: 5.,
                red: 0.,
                accumulated_yellows: 5.,
                recovery: 2.,
                banned: false,
                current_yellow: false
            }
        );
        let cup = card_status(&player, "prestige").unwrap();
        assert!(cup.banned);
        assert!(cup.current_yellow);
        assert_eq!(card_status(&player, "main_cup").unwrap().yellow, 8.);
        assert_eq!(card_status(&player, "world_final").unwrap().yellow, 11.);
        player
            .member_mut("card")
            .unwrap()
            .put("card2", Value::Vector(vec![-5., 0., 0., 0.]))
            .unwrap();
        assert!(
            card_status(&player, "premier").unwrap().banned,
            "any nonzero red marker bans, even with deferred recovery"
        );
        assert!(card_status(&player, "unknown").is_err());
        assert_eq!(
            card_status(&object(&[]), "unknown").unwrap(),
            CardStatus::default(),
            "native returns before resolving competition if there is no card member"
        );
    }
    #[test]
    fn field_order_filters_campaign_eligibility_and_sorts_indices_stably_before_cap() {
        let mut c = fixture();
        c.match_id = Some("premier".into());
        c.players = vec![object(&[("placement", Value::Vector(vec![6., 10.]))]); 20];
        for (id, pos) in [
            vec![3., 2.],
            vec![3., 0.],
            vec![2., 2.],
            vec![2., 2.],
            vec![0., -1.],
            vec![1., 1.],
            vec![0., 1.],
            vec![0., 2.],
        ]
        .into_iter()
        .enumerate()
        {
            c.players[id].put("placement", Value::Vector(pos)).unwrap();
        }
        c.players[5].put("trauma", Value::Number(1.)).unwrap();
        c.players[6]
            .put(
                "card",
                object(&[("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
            )
            .unwrap();
        c.players[7]
            .put(
                "card",
                object(&[("recover", Value::Vector(vec![-1., 0., 0., 0.]))]),
            )
            .unwrap();
        let before = c.players.clone();
        assert_eq!(
            c.gather_order().unwrap(),
            vec![1, 7, 2, 3, 0, 8, 9, 10, 11, 12, 13]
        );
        assert_eq!(c.players, before);
        assert_eq!(c.field_start_position(2, 0).unwrap(), [2, 2]);
        assert_eq!(c.field_start_position(2, 1).unwrap(), [9, 4]);
        assert!(
            c.field_start_position(4, 0).is_err(),
            "bench players have no field start"
        );
    }
    #[test]
    fn native_order_and_duplicate_unnamed_fields_survive_portable_snapshot() {
        let value = Value::Object(vec![
            (
                "".into(),
                Value::Object(vec![
                    ("placement".into(), Value::Vector(vec![3., -1.])),
                    ("replace".into(), Value::Text("del_pending".into())),
                ]),
            ),
            (
                "".into(),
                Value::Object(vec![
                    ("placement".into(), Value::Vector(vec![3., 0.])),
                    (
                        "tree".into(),
                        Value::Table(vec![("talent1".into(), Value::Number(1.))]),
                    ),
                ]),
            ),
        ]);
        let decoded: Value = serde_json::from_str(&serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(decoded, value);
        let Value::Object(entries) = decoded else {
            panic!("lost native array")
        };
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, entries[1].0);
        assert_ne!(entries[0].1, entries[1].1);
    }
}
