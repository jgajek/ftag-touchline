//! Native per-footballer tree bonuses. This does not modify global balance files.
use crate::format::{self, Reader, Result, Save, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Development {
    pub experience_tier: u8,
    pub talent_tier: u8,
    pub specialization_matches: u32,
}
// Preserve every unrelated serialized field, including packed vector fields.
pub struct Tree {
    schema: Option<u32>,
    keys: Vec<String>,
    tokens: Vec<Option<Vec<u8>>>,
    numbers: BTreeMap<String, f32>,
}
impl Tree {
    pub fn read(s: &Save, player: u32) -> Result<Self> {
        let id = s.follow(s.field(player, "tree")?)?;
        match s.value(id)? {
            Value::Map(ids, keys) => {
                let mut numbers = BTreeMap::new();
                let mut tokens = vec![];
                for (id, key) in ids.iter().zip(keys) {
                    if let Ok(n) = s.number(*id) {
                        numbers.insert(key.clone(), n);
                    }
                    tokens.push(Some(s.bytes[s.records[*id as usize].span.clone()].to_vec()));
                }
                Ok(Self {
                    schema: None,
                    keys: keys.clone(),
                    tokens,
                    numbers,
                })
            }
            Value::Packed(schema, range) => {
                let layout = s
                    .schemas
                    .get(*schema as usize)
                    .ok_or("Tree schema missing")?;
                if layout.children.iter().any(|c| !c.keys.is_empty()) {
                    return Err("Nested development tree is unsupported".into());
                }
                let b = &s.bytes[range.clone()];
                let mut r = Reader { b, p: 0 };
                let mut flags = 0u8;
                let mut tokens = vec![];
                let mut numbers = BTreeMap::new();
                for key in &layout.keys {
                    if flags & 1 != 0 {
                        flags >>= 1;
                        tokens.push(None);
                        continue;
                    }
                    flags >>= 1;
                    let start = r.p;
                    let t = r.byte()?;
                    let mut n = None;
                    match t {
                        15 => {
                            flags = r.byte()?;
                            tokens.push(None);
                            continue;
                        }
                        0 => {}
                        1 => {
                            n = Some(f32::from_bits(r.u()?));
                        }
                        30 => {
                            let p = r.take(2)?;
                            n = Some(i16::from_le_bytes(b[p].try_into().unwrap()) as f32);
                        }
                        31..=255 => {
                            n = Some(t as f32 - 143.);
                        }
                        2 | 6 => {
                            let n = r.u()? as usize;
                            r.take(n)?;
                        }
                        3 => {
                            let n = r.u()? as usize;
                            r.take(n * 2)?;
                        }
                        4 => {
                            let n = r.u()? as usize;
                            r.take(n * 4)?;
                        }
                        16 | 18 | 20 => {}
                        17 => {
                            let n = r.byte()? as usize + 1;
                            r.take(n)?;
                        }
                        19 => {
                            let n = r.byte()? as usize + 1;
                            r.take(n * 2)?;
                        }
                        21 => {
                            let n = r.byte()? as usize + 1;
                            r.take(n * 4)?;
                        }
                        _ => {
                            return Err(format!("Development tree token {t} is not yet supported"))
                        }
                    }
                    if let Some(n) = n {
                        numbers.insert(key.clone(), n);
                    }
                    tokens.push(Some(b[start..r.p].to_vec()));
                }
                if r.p != b.len() {
                    return Err("Unrecognized development tree data".into());
                }
                Ok(Self {
                    schema: Some(*schema),
                    keys: layout.keys.clone(),
                    tokens,
                    numbers,
                })
            }
            _ => Err("Development tree is unavailable".into()),
        }
    }
    pub fn number(&self, key: &str) -> Option<f32> {
        self.numbers.get(key).copied()
    }
    pub fn numbers(&self) -> BTreeMap<String, f32> {
        self.numbers.clone()
    }
    pub fn view(&self) -> Development {
        Development {
            experience_tier: self
                .numbers
                .get("experience")
                .copied()
                .unwrap_or(0.)
                .clamp(0., 2.) as u8,
            talent_tier: self
                .numbers
                .get("talent_length")
                .copied()
                .unwrap_or(0.)
                .clamp(0., 2.) as u8,
            specialization_matches: self
                .numbers
                .get("special_bonus")
                .copied()
                .unwrap_or(0.)
                .max(0.) as u32,
        }
    }
    pub fn write(self, s: &Save, d: &Development, appended: &mut Vec<Vec<u8>>) -> Result<Vec<u8>> {
        if d.experience_tier != self.view().experience_tier
            || d.talent_tier != self.view().talent_tier
        {
            return Err(
                "Learning-rate shortcuts are unavailable; use the specialization tree".into(),
            );
        }
        if d.specialization_matches > 1_000_000 {
            return Err("Invalid double positional XP match counter".into());
        }
        let values = vec![("special_bonus", d.specialization_matches as f32)];
        self.patch(s, &values, appended)
    }
    pub fn patch(
        mut self,
        s: &Save,
        values: &[(&str, f32)],
        appended: &mut Vec<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        for &(key, n) in values {
            let token = format::number_value(n);
            if let Some(i) = self.keys.iter().position(|k| k == key) {
                self.tokens[i] = Some(token);
            } else if self.schema.is_none() {
                self.keys.push(key.into());
                self.tokens.push(Some(token));
            } else {
                return Err(format!("This game version has no {key} development field"));
            }
        }
        if let Some(schema) = self.schema {
            let mut payload = vec![];
            for token in self.tokens {
                if let Some(b) = token {
                    payload.extend_from_slice(&b)
                } else {
                    payload.extend_from_slice(&[15, 0]);
                }
            }
            let mut out = vec![7];
            format::compact(schema as usize, &mut out);
            format::compact(payload.len(), &mut out);
            out.extend_from_slice(&payload);
            Ok(out)
        } else {
            let mut ids = vec![];
            for token in self.tokens {
                ids.push((s.records.len() + appended.len()) as u32);
                appended.push(token.unwrap_or_else(|| vec![0]));
            }
            Ok(format::map_value(&ids, &self.keys))
        }
    }
}
