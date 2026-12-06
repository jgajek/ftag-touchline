//! Explicit native league/weather context for arbitrary save-derived fixtures.
use crate::{
    format::{Result, Save, Value as Saved},
    roster::{Capture, Value},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Normal,
    Rain,
    Snow,
    Hot,
}
impl Weather {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Rain => "rain",
            Self::Snow => "snow",
            Self::Hot => "hot",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Competition {
    #[default]
    Auto,
    Amateur,
    Third,
    Second,
    First,
    Premier,
    Prestige,
    National,
    MainCup,
    ExtraCup,
    ThirdCup,
    WorldClub,
}
impl Competition {
    fn id(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Amateur => Some("amateur"),
            Self::Third => Some("third"),
            Self::Second => Some("second"),
            Self::First => Some("first"),
            Self::Premier => Some("premier"),
            Self::Prestige => Some("prestige"),
            Self::National => Some("national"),
            Self::MainCup => Some("main_cup"),
            Self::ExtraCup => Some("extra_cup"),
            Self::ThirdCup => Some("third_cup"),
            Self::WorldClub => Some("world_club"),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MatchContext {
    pub weather: Weather,
    /// Auto uses the home club's saved domestic tier, not a scheduled fixture.
    pub competition: Competition,
    #[serde(skip_serializing_if="Option::is_none")]
    pub cup:Option<crate::cup_fixture::Fixture>,
    /// Explicit virtual first league fixture with saved membership and no
    /// played results. This never promotes/advances a minimal saved country.
    #[serde(skip_serializing_if="Option::is_none")]
    pub league:Option<LeagueFixture>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum LeagueFixture {SeasonStart}
#[derive(Deserialize)]
pub(crate) struct LeagueRules {
    pub game_type: String,
    pub use_wait: bool,
    pub gain_class_exp: f32,
    pub injuries_enabled: bool,
    pub halftime_energy: f32,
    pub penalty_kicks:Option<u8>,
    pub nationality_quota:bool,
}
#[derive(Deserialize)]
pub(crate) struct Definitions {
    pub half_duration: f32,
    pub halves: u8,
    pub actions_per_turn: u32,
    pub substitutions: u32,
    nationality_default: f32,
    competitions: BTreeMap<String, LeagueRules>,
}

fn field(save: &Save, id: u32, key: &str) -> Result<u32> {
    save.follow(save.field(save.follow(id)?, key)?)
}
fn members(save: &Save, id: u32) -> Result<&[u32]> {
    match save.value(save.follow(id)?)? {
        Saved::Map(ids, _) => Ok(ids),
        _ => Err("Invalid native country/continent list".into()),
    }
}
fn optional_number(save: &Save, id: u32, key: &str) -> Result<f32> {
    match save.field(save.follow(id)?, key) {
        Ok(child) => {
            let child = save.follow(child)?;
            if matches!(save.value(child)?, Saved::Empty) {
                Ok(0.)
            } else {
                save.number(child)
            }
        }
        Err(_) => Ok(0.),
    }
}
pub(crate) fn country_record(save: &Save, world: u32, country: &str) -> Result<Option<u32>> {
    if let Some(id) = save.roots.get("player_country") {
        let id = save.follow(*id)?;
        if !matches!(save.value(id)?, Saved::Empty)
            && save.string(field(save, id, "country")?)? == country
        {
            return Ok(Some(id));
        }
    }
    for continent in members(save, field(save, world, "continent")?)? {
        for candidate in members(save, field(save, *continent, "country")?)? {
            if save.string(field(save, *candidate, "country")?)? == country {
                return Ok(Some(save.follow(*candidate)?));
            }
        }
    }
    Ok(None)
}

/// Native league substitution quota and the separate smart-formation gate.
/// These arbitrary fixtures have no broadcast context; home country is the
/// hypothetical human owner's country.
pub(crate) fn nationality(
    save: &Save,
    roster: &Capture,
    home_country: &str,
    competition: &str,
) -> Result<crate::roster::NationalityRules> {
    let disabled = || crate::roster::NationalityRules {
        minimum_native: None,
        formation_enabled: Some(false),
    };
    // init_team.legionary_limit/legionary_changes return before country
    // lookup unless the match has leagueLevel or is prestige/national.
    if !definitions().competitions.get(competition).ok_or("Unknown native nationality competition")?.nationality_quota {
        return Ok(disabled());
    }
    if roster
        .team_fields
        .iter()
        .any(|(k, v)| k == "national_team" && v.truthy())
    {
        return Ok(disabled());
    }
    if let Some(config) = save.roots.get("config") {
        if optional_number(save, *config, "hotseat")? != 0. {
            return Ok(disabled());
        }
    }
    let Some(world) = save.roots.get("world") else {
        return Ok(disabled());
    };
    let world = save.follow(*world)?;
    if matches!(save.value(world)?, Saved::Empty) {
        return Ok(disabled());
    }
    let country = roster
        .team_fields
        .iter()
        .find(|(k, _)| k == "country")
        .and_then(|(_, v)| v.text())
        .ok_or("Missing native squad country")?;
    let Some(id) = country_record(save, world, country)? else {
        return Ok(disabled());
    };
    let minimum = match save.field(id, "legionary_limit") {
        Ok(child) => save.number(save.follow(child)?)?,
        Err(_) => definitions().nationality_default,
    };
    if !minimum.is_finite() || minimum < 0. {
        return Err("Invalid native nationality quota".into());
    }
    Ok(crate::roster::NationalityRules {
        minimum_native: Some(minimum),
        formation_enabled: Some(
            minimum != 0.
                && (country == home_country || optional_number(save, id, "formation")? != 0.),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_context_rejects_unmodeled_competitions_weather_and_unknown_fields() {
        for input in [
            r#"{"weather":"wind"}"#,
            r#"{"competition":"national_team"}"#,
            r#"{"weater":"rain"}"#,
        ] {
            assert!(serde_json::from_str::<MatchContext>(input).is_err());
        }
        let context: MatchContext =
            serde_json::from_str(r#"{"weather":"snow","competition":"premier"}"#).unwrap();
        assert_eq!(context.weather.as_str(), "snow");
        assert_eq!(context.competition.id(), Some("premier"));
        let d = definitions();
        assert_eq!(d.competitions.len(), 11);
        assert!(d
            .competitions
            .values()
            .all(|r| r.gain_class_exp == 1. && r.injuries_enabled));
    }
    #[test]
    fn nationality_quota_follows_native_competition_gate() {
        for (id,rule) in &definitions().competitions {
            assert_eq!(rule.nationality_quota,matches!(id.as_str(),
                "amateur"|"third"|"second"|"first"|"premier"|"prestige"|"national"),"{id}");
        }
    }

    #[test]
    fn saved_medical_context_uses_campaign_counts_and_native_staff_bonuses() {
        let mut roster = crate::roster::tests::contact_fixture();
        roster.profile = true;
        for p in &mut roster.players {
            p.put("trauma", Value::Number(0.)).unwrap();
            p.put("trauma_recover", Value::Number(0.)).unwrap();
        }
        roster.players[0].put("trauma", Value::Number(10.)).unwrap();
        roster.players[1]
            .put("trauma_recover", Value::Number(3.))
            .unwrap();
        roster.team_fields = vec![
            ("trauma_age".into(), Value::Number(6.)),
            ("rdays".into(), Value::Number(5.)),
            ("config_ironman".into(), Value::Number(1.)),
            ("config_instant_energy".into(), Value::Number(0.)),
            (
                "trainers".into(),
                Value::Object(vec![
                    ("medic".into(), Value::Number(3.)),
                    ("massagist".into(), Value::Number(4.)),
                ]),
            ),
        ];
        let before = serde_json::to_value(&roster).unwrap();
        let team = medical_team(&roster).unwrap();
        assert!(team.profile && team.ironman);
        assert!(!team.instant_energy && !team.human_local_uncontrolled);
        assert_eq!((team.injured_count, team.injury_recovery_count), (1, 1));
        assert_eq!((team.trauma_age, team.remaining_days), (6., 5.));
        assert_eq!((team.medic_bonus, team.massagist_bonus), (60., 8.));
        assert_eq!(serde_json::to_value(&roster).unwrap(), before);
        roster.team_fields.last_mut().unwrap().1 =
            Value::Object(vec![("medic".into(), Value::Number(11.))]);
        assert!(medical_team(&roster).is_err());
    }
}
fn definitions() -> &'static Definitions {
    static DATA: OnceLock<Definitions> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/simulation-context.json")).unwrap()
    })
}
pub(crate) struct Resolved {
    pub weather: &'static str,
    pub competition: String,
    pub rules: &'static LeagueRules,
    pub time: &'static Definitions,
    pub cup:Option<crate::cup_fixture::Fixture>,
}
impl MatchContext {
    pub(crate) fn resolve(&self, save: &Save, home: u32) -> Result<Resolved> {
        let competition = self
            .competition
            .id()
            .map(str::to_string)
            .map(Ok)
            .unwrap_or_else(|| domestic_tier(save, home))?;
        let time = definitions();
        let rules = time
            .competitions
            .get(&competition)
            .ok_or("Unsupported native competition")?;
        let is_cup=rules.penalty_kicks.is_some();
        if is_cup && self.league.is_some() {return Err("A virtual league opener cannot carry cup competition facts".into());}
        if is_cup!=self.cup.is_some() {return Err("Cup competitions require explicit cup round/leg/group facts; league fixtures cannot carry cup facts".into());}
        if let Some(cup)=&self.cup {cup.validate()?;}
        if time.halves != 2
            || time.half_duration != 45.
            || time.actions_per_turn != 3
            || if is_cup {rules.penalty_kicks!=Some(5) || !rules.game_type.starts_with("single_cup_")} else {rules.game_type != "single_campaign"}
            || rules.halftime_energy != 8.
        {
            return Err("Unsupported native match lifecycle".into());
        }
        Ok(Resolved {
            weather: self.weather.as_str(),
            competition,
            rules,
            time,
            cup:self.cup.clone(),
        })
    }
}

/// Resolve a club through the country's native teams and league teamRef indices.
/// Record order, team IDs and club names are never substituted for membership.
pub fn domestic_tier(save: &Save, club: u32) -> Result<String> {
    let club = save.follow(club)?;
    let country = save.string(field(save, club, "country")?)?;
    let mut found = BTreeSet::new();
    for (index, record) in save.records.iter().enumerate() {
        let Saved::Map(_, keys) = &record.value else {
            continue;
        };
        if !["country", "teams", "league"]
            .iter()
            .all(|k| keys.iter().any(|x| x == k))
        {
            continue;
        }
        let root = index as u32;
        if save.string(field(save, root, "country")?)? != country {
            continue;
        }
        let Saved::Map(teams, _) = save.value(field(save, root, "teams")?)? else {
            continue;
        };
        let teams = teams
            .iter()
            .map(|id| save.follow(*id))
            .collect::<Result<Vec<_>>>()?;
        if !teams.contains(&club) {
            continue;
        }
        let levels = field(save, field(save, root, "league")?, "levels")?;
        collect_tiers(save, club, &teams, levels, &mut found)?;
    }
    // Older saves store the domestic association beside campaign.teams.
    // Membership in that exact saved list is required; no foreign tier is inferred.
    if found.is_empty() {
        if let Some(campaign) = save.roots.get("campaign") {
            if let (Ok(teams), Ok(association)) = (
                field(save, *campaign, "teams"),
                field(save, *campaign, "association"),
            ) {
                let teams = members(save, teams)?
                    .iter()
                    .map(|id| save.follow(*id))
                    .collect::<Result<Vec<_>>>()?;
                if teams.contains(&club) {
                    let levels = field(save, association, "levels")?;
                    collect_tiers(save, club, &teams, levels, &mut found)?;
                }
            }
        }
    }
    match found.len() {
        1 => Ok(found.into_iter().next().unwrap()),
        0 => Err(
            "Home club has no resolved domestic tier; provide an explicit supported competition"
                .into(),
        ),
        _ => Err("Home club belongs to multiple native domestic tiers".into()),
    }
}

fn collect_tiers(
    save: &Save,
    club: u32,
    teams: &[u32],
    levels: u32,
    found: &mut BTreeSet<String>,
) -> Result<()> {
    let Saved::Map(ids, names) = save.value(levels)? else {
        return Err("Unsupported native league levels".into());
    };
    for (level, name) in ids.iter().zip(names) {
        let refs = field(save, field(save, *level, "status")?, "teamRef")?;
        let indices = match save.value(refs)? {
            Saved::Map(ids, keys) if keys.iter().all(String::is_empty) => ids
                .iter()
                .map(|id| save.number(*id))
                .collect::<Result<Vec<_>>>()?,
            _ => save.vector(refs)?,
        };
        for position in indices {
            if !position.is_finite() || position < 0. || position.fract() != 0. {
                return Err("Invalid native league team index".into());
            }
            let id = teams
                .get(position as usize)
                .ok_or("Native league team index outside country list")?;
            if *id == club {
                found.insert(name.clone());
            }
        }
    }
    Ok(())
}

/// Same saved team/player fields and staff tables used by the read-only live reader.
pub(crate) fn medical_team(roster: &Capture) -> Result<crate::discipline::Team> {
    let field = |key: &str| {
        roster
            .team_fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    };
    let number = |key: &str| match field(key) {
        None | Some(Value::Null) => Ok(0.),
        Some(v) => v.number(),
    };
    let staff = field("trainers");
    if staff.is_some_and(|v| !matches!(v, Value::Null | Value::Object(_) | Value::Table(_))) {
        return Err("Invalid native medical staff table".into());
    }
    let bonus = |key: &str| -> Result<f32> {
        let rank = match staff.and_then(|s| s.member(key)) {
            None | Some(Value::Null) => 0.,
            Some(v) => v.number()?,
        };
        if !rank.is_finite() || rank.fract() != 0. || !(0. ..=10.).contains(&rank) {
            return Err("Invalid native medical staff rank".into());
        }
        crate::discipline::staff_bonus(key, rank as usize)
    };
    Ok(crate::discipline::Team {
        profile: roster.profile,
        human_local_uncontrolled: false,
        injury_recovery_count: roster
            .players
            .iter()
            .filter(|p| p.member("trauma_recover").is_some_and(Value::truthy))
            .count() as u32,
        injured_count: roster
            .players
            .iter()
            .filter(|p| p.member("trauma").is_some_and(Value::truthy))
            .count() as u32,
        trauma_age: number("trauma_age")?,
        ironman: field("config_ironman").is_some_and(Value::truthy),
        instant_energy: field("config_instant_energy").is_some_and(Value::truthy),
        national_team: field("national_team").is_some_and(Value::truthy),
        remaining_days: number("rdays")?,
        medic_bonus: bonus("medic")?,
        massagist_bonus: bonus("massagist")?,
        ..Default::default()
    })
}
