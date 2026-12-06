//! Read-only sponsor identity and contractual payments from the active manager.
use crate::{
    editor::Session,
    format::{Save, Value},
};
use serde::Serialize;
#[derive(Serialize, Clone, Debug)]
pub struct Sponsor {
    pub name_id: u32,
    pub name: String,
    pub payments: Vec<Payment>,
}
#[derive(Serialize, Clone, Debug)]
pub struct Payment {
    pub condition: String,
    pub amount: f32,
}
const NAMES: [&str; 17] = [
    "Electrohouse",
    "FootballBank",
    "Sporty",
    "King's Menu",
    "SlideX",
    "District 113",
    "Jaguarrr",
    "Entropy",
    "Royal Club A",
    "Trans Ether",
    "Media 5",
    "Premiero",
    "AutoSteel",
    "EST",
    "Vinchi",
    "Captain Willy",
    "WMS Group",
];
const CONDITIONS: [&str; 21] = [
    "Per match",
    "Per goal",
    "Per victory",
    "Per home victory",
    "Win every home match",
    "Promotion to next league",
    "Finish first in the league",
    "Win domestic cup",
    "Reach domestic cup final",
    "Reach domestic cup semifinals",
    "Win main continental cup",
    "Reach main continental cup final",
    "Reach main continental cup semifinals",
    "Win second continental cup",
    "Reach second continental cup final",
    "Reach second continental cup semifinals",
    "Win third continental cup",
    "Reach third continental cup final",
    "Reach third continental cup semifinals",
    "Win Club World Cup",
    "Reach Club World Cup final",
];
fn scalar(s: &Save, id: u32, key: &str) -> Option<f32> {
    s.number(s.field(id, key).ok()?).ok()
}
pub fn read(session: &Session) -> Option<Sponsor> {
    let s = &session.save;
    let id = s
        .field(session.manager, "sponsor")
        .or_else(|_| s.field(session.team, "sponsor"))
        .ok()?;
    let name_id = scalar(s, id, "nameId").or_else(|| s.number(id).ok())?;
    if !name_id.is_finite() || name_id < 0. || name_id.fract() != 0. {
        return None;
    }
    let name_id = name_id as u32;
    let name = NAMES
        .get(name_id as usize)
        .map(|x| x.to_string())
        .unwrap_or_else(|| format!("Sponsor #{}", name_id + 1));
    let types = s
        .field(id, "bonusTypes")
        .ok()
        .and_then(|i| match s.value(i).ok()? {
            Value::Sparse(..) | Value::Bytes(4, _) => s
                .vector(i)
                .ok()?
                .into_iter()
                .map(|n| {
                    if n.is_finite() && n >= 0. && n.fract() == 0. && n <= 255. {
                        Some(n as usize)
                    } else {
                        None
                    }
                })
                .collect::<Option<Vec<_>>>(),
            Value::Map(ids, _) => ids
                .iter()
                .map(|i| {
                    s.number(*i)
                        .ok()
                        .filter(|n| n.is_finite() && *n >= 0. && n.fract() == 0. && *n <= 255.)
                        .map(|n| n as usize)
                })
                .collect::<Option<Vec<_>>>(),
            _ => None,
        })
        .unwrap_or_default();
    let amounts = s
        .field(id, "bonusAmounts")
        .and_then(|i| s.vector(i))
        .unwrap_or_default();
    let payments = types
        .into_iter()
        .zip(amounts)
        .filter(|(_, n)| n.is_finite() && *n >= 0.)
        .map(|(t, amount)| Payment {
            condition: CONDITIONS
                .get(t)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("Contract condition {}", t + 1)),
            amount,
        })
        .collect();
    Some(Sponsor {
        name_id,
        name,
        payments,
    })
}
