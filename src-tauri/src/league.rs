//! Domestic league identity scope; fixtures, team IDs and playing data are preserved.
use crate::{
    editor::Session,
    format::{Result, Value},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Serialize, Clone, Debug)]
pub struct LeaguePlayer {
    pub id: u32,
    pub name: String,
    pub class: f32,
    pub number: Option<f32>,
}
#[derive(Serialize, Clone, Debug)]
pub struct LeagueClub {
    pub id: u32,
    pub name: String,
    pub level: String,
    pub players: Vec<LeaguePlayer>,
}
#[derive(Serialize, Clone, Debug)]
pub struct League {
    pub country: String,
    pub human_team: u32,
    pub clubs: Vec<LeagueClub>,
}
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct LeagueEdit {
    pub id: u32,
    pub name: Option<String>,
    #[serde(default)]
    pub players: BTreeMap<u32, String>,
}
impl Session {
    pub fn domestic_league(&self) -> Result<League> {
        let s = &self.save;
        let country = s.string(s.field(self.manager, "country")?)?;
        let root = s
            .records
            .iter()
            .enumerate()
            .find_map(|(i, r)| match &r.value {
                Value::Map(_, keys)
                    if ["country", "league", "teams"]
                        .iter()
                        .all(|k| keys.iter().any(|x| x == k))
                        && s.field(i as u32, "country")
                            .and_then(|id| s.string(id))
                            .ok()
                            .as_deref()
                            == Some(country.as_str()) =>
                {
                    Some(i as u32)
                }
                _ => None,
            });
        let (teams_id, levels) = if let Some(root) = root {
            (
                s.field(root, "teams")?,
                s.field(s.field(root, "league")?, "levels")?,
            )
        } else {
            // Older editions keep the player's domestic league in the association.
            if s.string(s.field(self.team, "country")?)? != country {
                return Err(
                    "The manager's country has no simulated domestic league in this save".into(),
                );
            }
            let campaign = *s.roots.get("campaign").ok_or("Missing campaign")?;
            (
                s.field(campaign, "teams")?,
                s.field(s.field(campaign, "association")?, "levels")?,
            )
        };
        let teams = match s.value(teams_id)? {
            Value::Map(ids, _) => ids,
            _ => return Err("Unsupported country team list".into()),
        };
        let (ids, keys) = match s.value(levels)? {
            Value::Map(ids, keys) => (ids, keys),
            _ => return Err("Unsupported league levels".into()),
        };
        let mut clubs = vec![];
        let mut seen = BTreeSet::new();
        for (level, key) in ids.iter().zip(keys) {
            let status = s.field(*level, "status")?;
            let refs_id = s.field(status, "teamRef")?;
            let refs = match s.value(refs_id)? {
                Value::Map(ids, keys) if keys.iter().all(|k| k.is_empty()) => ids
                    .iter()
                    .map(|id| s.number(*id))
                    .collect::<Result<Vec<_>>>()?,
                _ => s.vector(refs_id)?,
            };
            for index in refs {
                if !index.is_finite() || index.fract() != 0. || index < 0. {
                    return Err("Invalid league club index".into());
                }
                let id = s.follow(
                    *teams
                        .get(index as usize)
                        .ok_or("League club index outside country list")?,
                )?;
                if !seen.insert(id) {
                    return Err("Club appears in multiple league levels".into());
                }
                if s.string(s.field(id, "country")?)? != country {
                    return Err("League contains a club from another country".into());
                }
                let roster = match s.value(s.field(id, "list")?)? {
                    Value::Map(ids, _) => ids,
                    _ => return Err("Unsupported club roster".into()),
                };
                let players = roster
                    .iter()
                    .map(|p| {
                        let p = s.follow(*p)?;
                        Ok(LeaguePlayer {
                            id: p,
                            name: s.string(s.field(p, "name")?)?,
                            class: s.number(s.field(p, "class")?)?,
                            number: s.field(p, "number").and_then(|i| s.number(i)).ok(),
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                clubs.push(LeagueClub {
                    id,
                    name: s.string(s.field(id, "name")?)?.trim().into(),
                    level: key.clone(),
                    players,
                });
            }
        }
        Ok(League {
            country,
            human_team: self.team,
            clubs,
        })
    }
}
