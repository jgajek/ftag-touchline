//! One-shot, read-only snapshots of the installed Steam game's script runtime.
//! No debugger attachment, injected code, remote calls, suspension or writes.
use crate::{
    format::Result,
    play_calculator::{Footballer, Scene},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::{Debug::ReadProcessMemory, ToolHelp::*},
        Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ},
    },
};

#[derive(Serialize)]
pub struct LiveMatch {
    #[serde(skip_serializing_if="Option::is_none")]
    pub halftime_advice:Option<crate::halftime_advice::Advice>,
    pub scene: Scene,
    pub source: String,
    pub notices: Vec<String>,
    pub process_id: u32,
    pub draw_snapshot: Option<crate::draw_forecast::Snapshot>,
    pub contact_context: Option<crate::discipline::Captured>,
    /// Raw native scratch, distinct from the usable owned-ball projection.
    /// Explicit null is retained; old captures omitted this diagnostic field.
    #[serde(skip_serializing_if="Option::is_none")]
    pub native_ball_position:Option<crate::roster::Value>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub execution_snapshot:Option<crate::match_execution::Snapshot>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub fixture_observation:Option<crate::live_fixture::Observation>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub fixture_epoch:Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub scheduled_fixture:Option<crate::planning_fixture::Summary>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub match_accounting:Option<crate::match_ledger::Readout>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub live_review_capture:Option<String>,
    pub penalty_readout: Option<crate::penalty_advice::State>,
    pub native_ai_snapshot: Option<crate::native_ai::Snapshot>,
    /// Retained native terminal data, even after campaign replacement metadata
    /// has been disposed. This is an observation, not a resumable checkpoint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_readout: Option<TerminalReadout>,
}
#[derive(Serialize)]
pub struct TerminalReadout {
    pub state_fields: crate::roster::Value,
    pub teams: Vec<TerminalTeam>,
    pub campaign_generator: crate::draw_forecast::Generator,
    pub action_generator: crate::draw_forecast::Generator,
    pub ai_generator: crate::draw_forecast::Generator,
}
#[derive(Serialize)]
pub struct TerminalTeam {
    pub field_fields: crate::roster::Value,
    pub campaign_fields: crate::roster::Value,
    pub campaign_players: Vec<crate::roster::Value>,
    pub active: Vec<crate::roster::Identity>,
    pub changed: Vec<crate::roster::Identity>,
    pub disabled: Vec<crate::roster::Identity>,
    pub statistics: crate::roster::Statistics,
}
struct Handle(HANDLE);
fn captured_ball_position(native:Option<[i32;2]>,players:&BTreeMap<u32,crate::discipline::Player>,
    restarts:&[crate::discipline::Restart;2])->Result<[i32;2]> {
    if let Some(position)=native {return Ok(position);}
    // action.get_ball_pos resolves a retained team.ball slot to that player's
    // p. At the untouched human kickoff, ball_pos itself can still be null.
    let owners:Vec<_>=restarts.iter().enumerate().filter_map(|(side,r)|
        (0..=10).contains(&r.ball_slot).then(||side as u32*100+r.ball_slot as u32+1)).collect();
    let [owner]=owners.as_slice() else{return Err("Unset native ball position requires one retained owner".into());};
    players.get(owner).map(|p|p.position).ok_or("Retained ball owner is missing from the native cohort".into())
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Reader {
    handle: Handle,
    base: usize,
    budget: std::cell::Cell<usize>,
    penalty_manager_dispatch: Option<bool>,
    offer_rules_verified: bool,
}
// dataRef.match survives full time and the return to Squad > Opponent. Its
// campaign lifecycle, rather than the retained tactical board, owns this gate.
fn campaign_match_is_active(present:bool,step:Option<&str>)->bool {
    present && step!=Some("complete")
}
fn error() -> String {
    format!(
        "Cannot read the game: {}. Leave a match open at a planning turn, then retry.",
        std::io::Error::last_os_error()
    )
}
impl Reader {
    fn read(&self, address: usize, size: usize) -> Result<Vec<u8>> {
        let remaining = self
            .budget
            .get()
            .checked_sub(size)
            .ok_or("Live snapshot exceeded its read limit")?;
        if !(0x10000..0x0000_8000_0000_0000).contains(&address)
            || size > 1_048_576
            || address.checked_add(size).is_none()
        {
            return Err("Invalid game memory range".into());
        }
        self.budget.set(remaining);
        let mut bytes = vec![0; size];
        let mut got = 0;
        if size > 0
            && unsafe {
                ReadProcessMemory(
                    self.handle.0,
                    address as _,
                    bytes.as_mut_ptr() as _,
                    size,
                    &mut got,
                )
            } == 0
        {
            return Err(error());
        }
        if got != size {
            return Err("The game changed during the read. Retry at a planning turn.".into());
        }
        Ok(bytes)
    }
    fn u32(&self, a: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read(a, 4)?.try_into().unwrap()))
    }
    fn ptr(&self, a: usize) -> Result<usize> {
        Ok(u64::from_le_bytes(self.read(a, 8)?.try_into().unwrap()) as usize)
    }
    fn number(&self, n: usize) -> Result<f64> {
        if self.u32(n + 16)? != 2 {
            return Err("Expected a numeric match value".into());
        }
        let v = f32::from_le_bytes(self.read(n + 20, 4)?.try_into().unwrap()) as f64;
        if !v.is_finite() {
            return Err("Invalid match number".into());
        }
        Ok(v)
    }
    fn string_bytes(&self, a: usize) -> Result<Vec<u8>> {
        let len = self.u32(a)? as usize;
        if len > 4096 {
            return Err("Invalid game string length".into());
        }
        if len == 0 {
            return Ok(vec![]);
        }
        self.read(self.ptr(a + 8)?, len)
    }
    fn text(&self, n: usize) -> Result<String> {
        let t = self.u32(n + 16)?;
        let b = self.string_bytes(n + 24)?;
        let s = match t {
            4 => String::from_utf8(b).map_err(|_| "Invalid UTF-8 game text")?,
            8 | 1024 => {
                if b.len() % 2 != 0 {
                    return Err("Invalid wide game text".into());
                }
                String::from_utf16(
                    &b.chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect::<Vec<_>>(),
                )
                .map_err(|_| "Invalid UTF-16 game text")?
            }
            _ => return Err("Expected game text".into()),
        };
        Ok(s.trim_end_matches('\0').into())
    }
    fn entries(&self, count: usize, array: usize) -> Result<Vec<(String, usize)>> {
        if count > 4096 {
            return Err("Invalid game collection size".into());
        }
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let a = array + i * 24;
            let name = String::from_utf8(self.string_bytes(a)?).map_err(|_| "Invalid game key")?;
            out.push((name, self.ptr(a + 16)?));
        }
        Ok(out)
    }
    fn members(&self, n: usize) -> Result<Vec<(String, usize)>> {
        if ![16, 32].contains(&self.u32(n + 16)?) {
            return Err(
                "Open a match and leave it at a planning turn before reading the game.".into(),
            );
        }
        self.entries(self.u32(n + 48)? as usize, self.ptr(n + 56)?)
    }
    fn object(&self, n: usize) -> Result<BTreeMap<String, usize>> {
        Ok(self.members(n)?.into_iter().collect())
    }
    fn field(&self, n: usize, key: &str) -> Result<usize> {
        self.object(n)?
            .get(key)
            .copied()
            .ok_or_else(|| format!("The game's {key} field is unavailable"))
    }
    fn num(&self, n: usize, key: &str) -> Result<f64> {
        self.number(self.field(n, key)?)
    }
    fn native_link_id(&self, n: usize, key: &str) -> Result<Option<u32>> {
        let link = self.num(n, key)?;
        if !link.is_finite() || link.fract() != 0. || !(-1. ..=u32::MAX as f64).contains(&link) {
            return Err(format!("Invalid native {key} link"));
        }
        Ok((link >= 0.).then_some(link as u32))
    }
    fn optional_number(&self, n: usize, key: &str) -> Result<f64> {
        match self.object(n)?.get(key) {
            Some(value) if self.u32(value + 16)? != 0 => self.number(*value),
            _ => Ok(0.),
        }
    }
    fn truth(&self, n: usize) -> Result<bool> {
        Ok(match self.u32(n + 16)? {
            0 => false,
            2 => self.number(n)? != 0.,
            4 | 8 | 1024 => !self.text(n)?.is_empty(),
            16 | 32 => !self.members(n)?.is_empty(),
            _ => true,
        })
    }
    fn optional_flag(&self, n: usize, key: &str) -> Result<bool> {
        match self.object(n)?.get(key) {
            Some(value) => self.truth(*value),
            None => Ok(false),
        }
    }
    fn attribute_filter(&self, n: usize) -> Result<[f64; 4]> {
        // ScriptValue type64 is a contiguous native float vector, not an object.
        let bytes = self.u32(n + 24)? as usize;
        if self.u32(n + 16)? != 64 || bytes > 16 || bytes % 4 != 0 {
            return Err("Invalid native attribute filter vector".into());
        }
        let mut values = [0.; 4];
        if bytes != 0 {
            for (i, b) in self
                .read(self.ptr(n + 32)?, bytes)?
                .chunks_exact(4)
                .enumerate()
            {
                values[i] = f32::from_le_bytes(b.try_into().unwrap()) as f64;
                if !values[i].is_finite() {
                    return Err("Invalid native attribute filter value".into());
                }
            }
        }
        Ok(values)
    }
    fn attribute_patches(
        &self,
        n: usize,
        team: u8,
        genius_factor: f64,
    ) -> Result<Vec<crate::match_attributes::Patch>> {
        let base = self.field(self.field(n, "base")?, "param")?;
        let base: [f64; 4] = [
            self.num(base, "prec")?,
            self.num(base, "pass")?,
            self.num(base, "atak")?,
            self.num(base, "cont")?,
        ];
        let mut result = vec![];
        for (_, p) in self.members(self.field(n, "patch")?)? {
            let fields = self.object(p)?;
            let id = self.text(self.field(p, "id")?)?;
            let mut filter = [0.; 4];
            if let Some(v) = fields.get("param_filter") {
                if self.u32(v + 16)? != 0 {
                    filter = self
                        .attribute_filter(*v)
                        .map_err(|e| format!("Patch {id}: {e}"))?;
                }
            }
            let turn_age = fields
                .get("turn_age")
                .map(|v| self.number(*v))
                .transpose()?;
            if turn_age.is_some_and(|v| v.fract() != 0. || !(0. ..=1000000.).contains(&v)) {
                return Err("Invalid native patch turn age".into());
            }
            let mut patch = crate::match_attributes::Patch {
                id: id.clone(),
                turn_age: turn_age.map(|v| v as u32),
                boost_param: self.optional_number(p, "boost_param")? as f32,
                modeled: true,
                ..Default::default()
            };
            if let Some(age) = fields.get("action_age") {
                let age = self.number(*age)?;
                if age.fract() != 0. || !(-1000000. ..=1000000.).contains(&age) {
                    return Err("Invalid native patch action age".into());
                }
                patch.action_age = Some(age as i32);
            }
            match id.as_str() {
                "control" | "strong_control" | "body_defense" => {
                    filter[3] = self.optional_number(p, "v")?;
                    patch.initial_skill_delta = self.optional_number(p, "skill")?;
                    patch.passive_skill_delta = patch.initial_skill_delta;
                }
                "nice_pass" => filter[1] = (base[1] as f32 * self.num(p, "v")? as f32) as f64,
                "class_bonus_gk" => {
                    for a in 0..4 {
                        filter[a] = (filter[a] as f32 * base[a] as f32) as f64;
                    }
                }
                "pressing_target" => {
                    // The disabled Hard Pressing skill also uses this ID for
                    // an empty marker. It has neither a source nor a penalty.
                    if !fields.contains_key("damp_skill") {
                        result.push(patch);
                        continue;
                    }
                    let source = self.num(p, "source")?;
                    if source.fract() != 0. || !(0. ..=10.).contains(&source) {
                        return Err("Invalid native pressing patch source".into());
                    }
                    patch.source = Some((1 - team) as u32 * 100 + source as u32 + 1);
                    patch.passive_skill_delta = -self.num(p, "damp_skill")?;
                    if fields.contains_key("v") {
                        patch.blocks_movement = true;
                        filter.fill(self.num(p, "v")?);
                    } else {
                        patch.initial_skill_delta = patch.passive_skill_delta;
                        for k in 0..3 {
                            let a = self.num(p, &format!("i{k}"))?;
                            if a.fract() != 0. || !(0. ..=3.).contains(&a) {
                                return Err("Invalid pressing attribute index".into());
                            }
                            filter[a as usize] = self.num(p, &format!("v{k}"))?;
                        }
                    }
                }
                "luck" => {
                    // Installed param.luck.param_bonus and param.luck.skill.
                    filter = base.map(|v| (v as f32 * 0.30000001192092896f32) as f64);
                    patch.initial_skill_delta = 2. * genius_factor;
                    patch.passive_skill_delta = patch.initial_skill_delta;
                    patch.luck_delta = 1;
                    patch.action_energy_delta = self.optional_number(n, "luck_energy_loss")? as f32;
                }
                "kick_forward" | "lofted_pass" => {}
                "block_view" => {
                    let source = self.num(p, "source")?;
                    if source.fract() != 0. || !(0. ..=10.).contains(&source) {
                        return Err("Invalid native goalkeeper-view source".into());
                    }
                    patch.source = Some((1 - team) as u32 * 100 + source as u32 + 1);
                }
                "hard_pressing" | "hard_pressing_target" => {}
                _ => patch.modeled = false,
            }
            patch.attribute_delta = filter.map(|v| v * 100.);
            result.push(patch);
        }
        Ok(result)
    }
    // ScriptValue type 8192 references an immutable native table. It uses
    // 80-byte values and 16-byte keys, distinct from runtime ScriptValues.
    fn constant_member(&self, root: usize, key: &str) -> Result<Option<(usize, usize)>> {
        if self.u32(root)? != 0 {
            return Err("Expected native constant table".into());
        }
        let count = self.u32(root + 40)? as usize;
        if count > 4096 || count != self.u32(root + 56)? as usize {
            return Err("Invalid native constant table dimensions".into());
        }
        let keys = self.ptr(root + 48)?;
        let values = self.ptr(root + 64)?;
        for i in 0..count {
            if self.string_bytes(keys + i * 16)? == key.as_bytes() {
                return Ok(Some((i, values + i * 80)));
            }
        }
        Ok(None)
    }
    fn table_text(&self, n: usize, key: &str) -> Result<Option<String>> {
        if self.u32(n + 16)? != 8192 {
            return self.object(n)?.get(key).map(|v| self.text(*v)).transpose();
        }
        self.constant_member(self.ptr(n + 40)?, key)?
            .map(|(_, v)| {
                let bytes = self.string_bytes(v + 8)?;
                match self.u32(v)? {
                    4 => String::from_utf8(bytes).map_err(|_| "Invalid native table text".into()),
                    8 if bytes.len() % 2 == 0 => String::from_utf16(
                        &bytes
                            .chunks_exact(2)
                            .map(|b| u16::from_le_bytes([b[0], b[1]]))
                            .collect::<Vec<_>>(),
                    )
                    .map_err(|_| "Invalid native table text".into()),
                    _ => Err("Expected native table text".into()),
                }
            })
            .transpose()
    }
    fn table_number(&self, n: usize, key: &str) -> Result<Option<f64>> {
        let constant = match self.u32(n + 16)? {
            8192 => self
                .constant_member(self.ptr(n + 40)?, key)?
                .map(|(_, v)| v),
            // Native packed tree instance: schema uses immutable table keys;
            // each 32-byte field either overrides its default or has type -1.
            327680 => {
                let instance = self.ptr(n + 40)?;
                let schema = self.ptr(instance + 16)?;
                let count = self.u32(instance + 48)? as usize;
                if count > 4096 || count != self.u32(schema + 40)? as usize {
                    return Err("Invalid native perk-tree dimensions".into());
                }
                if let Some((index, default)) = self.constant_member(schema, key)? {
                    let value = self.ptr(instance + 56)? + index * 32;
                    Some(if self.u32(value)? == u32::MAX {
                        default
                    } else {
                        value
                    })
                } else {
                    None
                }
            }
            _ => {
                return self
                    .object(n)?
                    .get(key)
                    .map(|value| self.number(*value))
                    .transpose()
            }
        };
        constant
            .map(|v| {
                if self.u32(v)? == 0 {
                    return Ok(0.);
                }
                if self.u32(v)? != 2 {
                    return Err("Expected numeric native table setting".into());
                }
                let value = f32::from_le_bytes(self.read(v + 4, 4)?.try_into().unwrap()) as f64;
                if !value.is_finite() {
                    return Err("Invalid native table number".into());
                }
                Ok(value)
            })
            .transpose()
    }
    fn roster_vector(&self, n: usize) -> Result<Vec<f32>> {
        if self.u32(n + 16)? != 64 {
            return Err("Expected native roster vector".into());
        }
        let bytes = self.u32(n + 24)? as usize;
        if bytes > 16384 || bytes % 4 != 0 {
            return Err("Invalid native roster vector size".into());
        }
        if bytes == 0 {
            return Ok(vec![]);
        }
        let values: Vec<_> = self
            .read(self.ptr(n + 32)?, bytes)?
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        if values.iter().any(|v| !v.is_finite()) {
            return Err("Invalid native roster vector value".into());
        }
        Ok(values)
    }
    fn roster_value(
        &self,
        n: usize,
        depth: usize,
        budget: &mut usize,
    ) -> Result<crate::roster::Value> {
        use crate::roster::Value;
        if depth > 20 || *budget == 0 {
            return Err("Native roster snapshot exceeds its bounds".into());
        }
        *budget -= 1;
        Ok(match self.u32(n + 16)? {
            0 => Value::Null,
            2 => Value::Number(self.number(n)?),
            4 | 8 | 1024 => Value::Text(self.text(n)?),
            64 => Value::Vector(self.roster_vector(n)?),
            16 | 32 => Value::Object(
                self.members(n)?
                    .into_iter()
                    .map(|(k, v)| {
                        let value = self
                            .roster_value(v, depth + 1, budget)
                            .map_err(|e| format!("{k}: {e}"))?;
                        Ok((k, value))
                    })
                    .collect::<Result<_>>()?,
            ),
            kind @ (8192 | 327680) => self.roster_table(kind, self.ptr(n + 40)?, budget)?,
            393216 => self.roster_array(self.ptr(n + 40)?, budget, depth + 1)?,
            kind => return Err(format!("Unsupported native roster value type {kind}")),
        })
    }
    /// Native typed arrays expose ordered unnamed elements. Decode their
    /// materialized rows, including per-row table overrides, into the same
    /// portable sequence representation used by ordinary native arrays.
    fn roster_array(
        &self,
        array: usize,
        budget: &mut usize,
        depth: usize,
    ) -> Result<crate::roster::Value> {
        if depth > 20 {
            return Err("Native roster array nesting exceeds its bounds".into());
        }
        let count = self.u32(array + 48)? as usize;
        if count > 4096 || count > *budget {
            return Err("Invalid native roster typed-array size".into());
        }
        let cells = self.ptr(array + 56)?;
        let mut values = Vec::with_capacity(count);
        for i in 0..count {
            if *budget == 0 {
                return Err("Native roster array snapshot exceeds its bounds".into());
            }
            *budget -= 1;
            let cell = cells + i * 32;
            let value = match self.u32(cell)? {
                kind @ (8192 | 327680) =>
                    self.roster_table_depth(kind, self.ptr(cell + 24)?, budget, depth + 1),
                393216 => self.roster_array(self.ptr(cell + 24)?, budget, depth + 1),
                _ => self.roster_constant(cell),
            }.map_err(|e| format!("[{i}]: {e}"))?;
            values.push((String::new(), value));
        }
        Ok(crate::roster::Value::Object(values))
    }
    fn roster_table(
        &self,
        kind: u32,
        instance: usize,
        budget: &mut usize,
    ) -> Result<crate::roster::Value> {
        self.roster_table_depth(kind, instance, budget, 0)
    }
    fn roster_table_depth(
        &self,
        kind: u32,
        instance: usize,
        budget: &mut usize,
        depth: usize,
    ) -> Result<crate::roster::Value> {
        use crate::roster::Value;
        if depth > 16 {
            return Err("Native roster table nesting exceeds its bounds".into());
        }
        let root = if kind == 8192 {
            instance
        } else {
            self.ptr(instance + 16)?
        };
        let count = self.u32(root + 40)? as usize;
        if count > 4096 {
            return Err("Invalid native roster table size".into());
        }
        let keys = self.ptr(root + 48)?;
        let defaults = self.ptr(root + 64)?;
        let mut fields = vec![];
        for i in 0..count {
            if *budget == 0 {
                return Err("Native roster snapshot exceeds its bounds".into());
            }
            *budget -= 1;
            let key = String::from_utf8(self.string_bytes(keys + i * 16)?)
                .map_err(|_| "Invalid native roster table key")?;
            let mut cell = defaults + i * 80;
            let mut inline = true;
            if kind == 327680 {
                let candidate = self.ptr(instance + 56)? + i * 32;
                if self.u32(candidate)? != u32::MAX {
                    cell = candidate;
                    inline = false;
                }
            }
            // Nested constant tables are embedded roots, not tag0 null cells.
            // Packed overrides are only32 bytes and must never read +56.
            let value = if inline && self.u32(cell + 56)? != 0 {
                self.roster_table_depth(8192, cell, budget, depth + 1)?
            } else if matches!(self.u32(cell)?, 8192 | 327680) {
                self.roster_table_depth(self.u32(cell)?, self.ptr(cell + 24)?, budget, depth + 1)?
            } else if self.u32(cell)? == 393216 {
                self.roster_array(self.ptr(cell + 24)?, budget, depth + 1)?
            } else {
                self.roster_constant(cell)?
            };
            fields.push((key, value));
        }
        Ok(Value::Table(fields))
    }
    fn roster_statistics(
        &self,
        team: usize,
        budget: &mut usize,
    ) -> Result<crate::roster::Statistics> {
        let node = self.field(team, "man_stat")?;
        if self.u32(node + 16)? != 393216 {
            return Err("Expected native typed match-stat array".into());
        }
        let array = self.ptr(node + 40)?;
        let count = self.u32(array + 48)? as usize;
        if count > 4096 || count > *budget {
            return Err("Invalid native match-stat array size".into());
        }
        let cells = self.ptr(array + 56)?;
        let template = self.roster_table(8192, self.ptr(array + 16)?, budget)?;
        let mut players = Vec::with_capacity(count);
        for i in 0..count {
            if *budget == 0 {
                return Err("Native match-stat snapshot exceeds its bounds".into());
            }
            *budget -= 1;
            let cell = cells + i * 32;
            let value = match self.u32(cell)? {
                kind @ (8192 | 327680) => self.roster_table(kind, self.ptr(cell + 24)?, budget)?,
                _ => self.roster_constant(cell)?,
            };
            players.push(value);
        }
        let mut trace = vec![];
        for (key, value) in self.members(self.field(team, "match_trace")?)? {
            // last_pass aliases a field player. Use the same portable field
            // decoder as active/changed/disabled, whose ordered patches are
            // imported separately in Runtime.patches. Decoding the alias as
            // an arbitrary object would duplicate raw patch callback data.
            let decoded = if key == "last_pass" && [16, 32].contains(&self.u32(value + 16)?) {
                crate::field_player::capture_runtime_fields(self.members(value)?, |v| {
                    self.roster_value(v, 0, budget)
                })?
            } else { self.roster_value(value, 0, budget)? };
            trace.push((key, decoded));
        }
        Ok(crate::roster::Statistics {
            players,
            template,
            trace: crate::roster::Value::Object(trace),
        })
    }
    fn roster_constant(&self, cell: usize) -> Result<crate::roster::Value> {
        use crate::roster::Value;
        Ok(match self.u32(cell)? {
            0 => Value::Null,
            2 => {
                let v = f32::from_le_bytes(self.read(cell + 4, 4)?.try_into().unwrap());
                if !v.is_finite() {
                    return Err("Invalid native roster table number".into());
                }
                Value::Number(v as f64)
            }
            kind @ (4 | 8) => {
                let b = self.string_bytes(cell + 8)?;
                let value = if kind == 4 {
                    String::from_utf8(b).map_err(|_| "Invalid native roster table text")?
                } else {
                    if b.len() % 2 != 0 {
                        return Err("Invalid native roster table wide text".into());
                    }
                    String::from_utf16(
                        &b.chunks_exact(2)
                            .map(|v| u16::from_le_bytes(v.try_into().unwrap()))
                            .collect::<Vec<_>>(),
                    )
                    .map_err(|_| "Invalid native roster table wide text")?
                };
                Value::Text(value.trim_end_matches('\0').into())
            }
            64 => {
                let bytes = self.u32(cell + 8)? as usize;
                if bytes > 16384 || bytes % 4 != 0 {
                    return Err("Invalid native roster table vector".into());
                }
                let v = if bytes == 0 {
                    vec![]
                } else {
                    self.read(self.ptr(cell + 16)?, bytes)?
                        .chunks_exact(4)
                        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                        .collect::<Vec<_>>()
                };
                if v.iter().any(|x| !x.is_finite()) {
                    return Err("Invalid native roster table vector value".into());
                }
                Value::Vector(v)
            }
            kind => return Err(format!("Unsupported native roster table value {kind}")),
        })
    }
    fn roster_identity(
        &self,
        n: usize,
        side: usize,
        genius_factor: f64,
        nation_skills: &crate::roster::Value,
    ) -> Result<crate::roster::Identity> {
        let integer = |key: &str, max: f64| -> Result<u32> {
            let v = self.num(n, key)?;
            if v.fract() != 0. || !(0. ..=max).contains(&v) {
                return Err(format!("Invalid native roster {key}"));
            }
            Ok(v as u32)
        };
        let p0 = self.field(n, "p0")?;
        let mut budget = 12000;
        let runtime = crate::roster::Runtime {
            values: crate::field_player::capture_runtime_fields(self.members(n)?, |v| {
                self.roster_value(v, 0, &mut budget)
            })?.into(),
            patches: self.attribute_patches(n, side as u8, genius_factor)?,
            nation_definition: nation_skills
                .member(&self.text(self.field(n, "nation")?)?)
                .cloned(),
        };
        Ok(crate::roster::Identity {
            field_id: side as u32 * 100 + integer("id", 10.)? + 1,
            manage_id: integer("manage_id", 4095.)?,
            link_id: integer("link_id", 1000000.)?,
            card: integer("card", 2.)? as u8,
            injured: self.optional_flag(n, "trauma")?,
            energy: self.num(n, "energy")? as f32,
            position: self.position(self.field(n, "p")?)?,
            start_position: if self.u32(p0 + 16)? == 0 {
                None
            } else {
                Some(self.position(p0)?)
            },
            class_exp: self.roster_vector(self.field(n, "class_exp")?)?,
            success_count: self.num(n, "success_count")? as f32,
            fake_parameters: if self.optional_flag(n, "fake_param")? {
                let fake = self.field(n, "fake_param")?;
                // base.param is normally an ordered, named native object, not
                // the packed campaign param_f vector that it will update.
                let attributes =
                    self.roster_value(self.field(self.field(fake, "base")?, "param")?, 0, &mut 64)?;
                Some(crate::roster::FakeParameters::from_native(
                    attributes,
                    self.num(n, "genius_f")? as f32,
                )?)
            } else {
                None
            },
            runtime: Some(runtime),
        })
    }
    fn roster_display_name(&self, team: usize, man: usize) -> Result<String> {
        let fields = self.object(man)?;
        if !fields.contains_key("team") {
            let first = self
                .members(man)?
                .first()
                .map(|(_, v)| *v)
                .ok_or("Empty native player-name selection")?;
            return self.text(self.field(first, "name")?);
        }
        let name = self.text(self.field(man, "name")?)?;
        if name.len() > 1 && name.starts_with('+') {
            return Ok(name[1..].to_string());
        }
        if let Some(chat) = self.object(team)?.get("chat_name") {
            let list = self.members(self.field(*chat, "man")?)?;
            for (index, (_, candidate)) in list.iter().enumerate() {
                if *candidate == man
                    || [16, 32].contains(&self.u32(*candidate + 16)?)
                        && self.ptr(*candidate + 56)? == self.ptr(man + 56)?
                {
                    let names = self.members(self.field(*chat, "name")?)?;
                    return self.text(names.get(index).ok_or("Missing native chat player name")?.1);
                }
            }
        }
        Ok(name)
    }
    fn roster_capture(
        &self,
        t: usize,
        info: usize,
        side: usize,
        limited_formation: bool,
        campaign_globals: &BTreeMap<String, usize>,
        nation_skills: &crate::roster::Value,
        anger_rate: f32,
        completed: bool,
    ) -> Result<crate::roster::Capture> {
        let owner = self.field(t, "player")?;
        let data = self.field(owner, "team")?;
        let mut budget = 50000;
        let players = self
            .members(self.field(data, "list")?)?
            .into_iter()
            .map(|(_, n)| {
                crate::field_player::capture_campaign_player_fields(self.members(n)?, |v| {
                    self.roster_value(v, 0, &mut budget)
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let replacement = match self.object(data)?.get("replacement") {
            Some(n) => self.roster_value(*n,0,&mut budget)?,
            None if completed => crate::roster::Value::Null,
            None => return Err("The game's replacement field is unavailable".into()),
        };
        let mut team_fields = vec![];
        for (key, n) in self.members(data)? {
            if [
                "name",
                "country",
                "id",
                "order",
                "ai_favorites",
                "trainers",
                "native",
                "aspiration",
                "rdays",
                "formation_backup",
                "config_difficult_start",
                "last_match",
                "number12",
                "check_squad",
                "national_power",
                "trophy",
            ]
            .contains(&key.as_str())
            {
                team_fields.push((key, self.roster_value(n, 0, &mut budget)?));
            }
        }
        let identities = |key: &str| -> Result<Vec<_>> {
            self.members(self.field(t, key)?)?
                .into_iter()
                .map(|(_, n)| {
                    self.roster_identity(n, side, self.num(info, "genius_factor")?, nation_skills)
                })
                .collect()
        };
        let human = self.optional_flag(owner, "human")?;
        let logic = self.field(t, "logic_state")?;
        Ok(crate::roster::Capture {
            human,
            profile: self.optional_flag(owner, "profile")?,
            local: self.optional_flag(owner, "local")?,
            automatic: [16, 32].contains(&self.u32(logic + 16)?)
                && self.optional_flag(logic, "auto")?
                && !(human && self.optional_number(info, "simulate")? == 1.),
            top_club: self.optional_flag(owner, "top_club")?,
            limited_formation: Some(limited_formation),
            score: self.num(t, "score")? as f32,
            match_id: self
                .object(info)?
                .get("match_id")
                .map(|n| -> Result<Option<String>> {
                    Ok(if self.u32(n + 16)? == 0 {
                        None
                    } else {
                        Some(self.text(*n)?)
                    })
                })
                .transpose()?
                .flatten(),
            team_fields,
            players,
            replacement,
            active: identities("list")?,
            changed: identities("changed_list")?,
            disabled: identities("disabled_list")?,
            statistics: Some(self.roster_statistics(t, &mut budget)?),
            nationality: Some(self.roster_native_quota(data, info, campaign_globals)?),
            formation_context: Some({
                let country = self.field(data, "country")?;
                let nation = if self.truth(country)? {
                    nation_skills.member(&self.text(country)?)
                } else {
                    None
                };
                let config = *campaign_globals
                    .get("config")
                    .ok_or("Missing native campaign config")?;
                crate::roster::FormationContext {
                    global_hard: self.truth(config)?
                        && self.optional_flag(config, "difficult_start")?,
                    repair_hard: self.optional_flag(info, "difficult_start")?,
                    nation_universal: nation.is_some_and(|n| n.member("universal").is_some()),
                    nation_intercept: nation
                        .and_then(|n| n.member("skill"))
                        .and_then(|v| v.text())
                        == Some("skill_intercept"),
                }
            }),
            reload: Some({
                let integer = |key: &str, low: f64, high: f64| -> Result<f64> {
                    let n = self.num(t, key)?;
                    if n.fract() != 0. || !(low..=high).contains(&n) {
                        return Err(format!("Invalid native reload {key}"));
                    }
                    Ok(n)
                };
                crate::roster::ReloadState {
                    next_link_id: integer("link_id_count", 0., 1000000.)? as u32,
                    ball_slot: integer("ball", -1., 10.)? as i32,
                    first_kicker_slot: integer("ball0", 0., 10.)? as usize,
                    license_game: self
                        .table_text(self.field(info, "game_type")?, "id")?
                        .ok_or("Missing native game-type ID")?
                        == "single_license",
                    anger_rate,
                    motivation: self
                        .object(data)?
                        .get("motivation")
                        .map(|n| self.roster_value(*n, 0, &mut budget))
                        .transpose()?,
                    nation_definitions: nation_skills.clone(),
                    display_names: Some(
                        self.members(self.field(data, "list")?)?
                            .into_iter()
                            .map(|(_, p)| {
                                if self.u32(p + 16)? == 0 {
                                    Ok(None)
                                } else {
                                    self.roster_display_name(data, p).map(Some)
                                }
                            })
                            .collect::<Result<Vec<_>>>()?,
                    ),
                }
            }),
        })
    }
    fn roster_native_quota(
        &self,
        team: usize,
        info: usize,
        campaign: &BTreeMap<String, usize>,
    ) -> Result<crate::roster::NationalityRules> {
        let disabled = || crate::roster::NationalityRules {
            minimum_native: None,
            formation_enabled: Some(false),
        };
        let config = *campaign
            .get("config")
            .ok_or("Missing native campaign config")?;
        let world = *campaign
            .get("world")
            .ok_or("Missing native campaign world")?;
        if (self.truth(config)? && self.optional_flag(config, "hotseat")?)
            || self.optional_flag(team, "national_team")?
            || !self.truth(world)?
        {
            return Ok(disabled());
        }
        let match_node = self.field(info, "match_id")?;
        if self.u32(match_node + 16)? == 0 {
            return Ok(disabled());
        }
        let competition = self.text(match_node)?;
        // Installed campaign/def/match_type.table: these five entries have
        // leagueLevel; prestige/national are the script's two explicit cases.
        if ![
            "amateur", "third", "second", "first", "premier", "prestige", "national",
        ]
        .contains(&competition.as_str())
        {
            return Ok(disabled());
        }
        let country_id = self.field(team, "country")?;
        if !self.truth(country_id)? {
            return Ok(disabled());
        }
        let id = self.text(country_id)?;
        let player_country = *campaign
            .get("player_country")
            .ok_or("Missing native player country")?;
        let mut country = None;
        if self.truth(player_country)? && self.text(self.field(player_country, "country")?)? == id {
            country = Some(player_country);
        } else {
            for (_, continent) in self.members(self.field(world, "continent")?)? {
                for (_, candidate) in self.members(self.field(continent, "country")?)? {
                    if self.text(self.field(candidate, "country")?)? == id {
                        country = Some(candidate);
                        break;
                    }
                }
                if country.is_some() {
                    break;
                }
            }
        }
        let Some(country) = country else {
            return Ok(disabled());
        };
        let minimum = if let Some(value) = self.object(country)?.get("legionary_limit") {
            self.number(*value)? as f32
        } else {
            // Installed managerMain.legionary_limit.default.
            6.
        };
        if !minimum.is_finite() || minimum < 0. {
            return Err("Invalid native nationality quota".into());
        }
        // formation.test_legionary_limit enables quota-aware formation search
        // for the player's country, countries with formation enabled, or any
        // current broadcast. It does not change the substitution restriction.
        let mut smart = false;
        if minimum != 0. {
            smart = self.optional_flag(country, "formation")? || country == player_country;
            let campaign_data = *campaign
                .get("campaign")
                .ok_or("Missing native campaign data")?;
            let association = self.field(campaign_data, "association")?;
            if self.truth(association)? && self.optional_flag(association, "current_broadcast")? {
                smart = true;
            }
        }
        Ok(crate::roster::NationalityRules {
            minimum_native: Some(minimum),
            formation_enabled: Some(smart),
        })
    }
    fn position(&self, n: usize) -> Result<[i32; 2]> {
        if self.u32(n + 16)? != 64 || self.u32(n + 24)? != 8 {
            return Err("Invalid match position".into());
        }
        let b = self.read(self.ptr(n + 32)?, 8)?;
        let mut out = [0; 2];
        for i in 0..2 {
            let f = f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
            if !f.is_finite() || f.fract() != 0.0 || f.abs() > 100.0 {
                return Err("Invalid pitch coordinates".into());
            }
            out[i] = f as i32;
        }
        Ok(out)
    }
    fn modules(
        &self,
        group: usize,
        seen: &mut BTreeSet<usize>,
        out: &mut BTreeMap<String, usize>,
    ) -> Result<()> {
        if seen.contains(&group) {
            return Ok(());
        }
        if seen.len() >= 128 {
            return Err("Game module nesting exceeded its limit".into());
        }
        seen.insert(group);
        let count = self.u32(group + 24)? as usize;
        if count > 4096 {
            return Err("Invalid game module count".into());
        }
        let array = self.ptr(group + 32)?;
        for i in 0..count {
            let m = self.ptr(array + 8 * i)?;
            let blob = self.ptr(m + 40)?;
            let len = self.u32(blob + 8)? as usize;
            if len > 1024 {
                return Err("Invalid game module path".into());
            }
            let relative = self.u32(blob + 12)? as i32;
            let addr = (blob + 12)
                .checked_add_signed(relative as isize)
                .ok_or("Invalid module path address")?;
            let name =
                String::from_utf8(self.read(addr, len)?).map_err(|_| "Invalid module path")?;
            out.insert(name, m);
        }
        let count = self.u32(group + 64)? as usize;
        if count > 128 {
            return Err("Invalid module group count".into());
        }
        let array = self.ptr(group + 72)?;
        for i in 0..count {
            self.modules(self.ptr(array + 8 * i)?, seen, out)?;
        }
        Ok(())
    }
    fn planning_modules(&self, group:usize, seen:&mut BTreeSet<usize>, out:&mut Vec<usize>)->Result<()> {
        if !seen.insert(group){return Ok(());}
        if seen.len()>128{return Err("Planning module nesting exceeds its limit".into());}
        let count=self.u32(group+24)? as usize;if count>4096{return Err("Invalid planning module count".into());}
        let array=self.ptr(group+32)?;
        for i in 0..count {
            let m=self.ptr(array+8*i)?;let blob=self.ptr(m+40)?;let len=self.u32(blob+8)? as usize;
            if len>1024{return Err("Invalid planning module path".into());}
            let addr=(blob+12).checked_add_signed(self.u32(blob+12)? as i32 as isize).ok_or("Invalid planning module address")?;
            if self.read(addr,len)?==b"script\\ui\\manager\\view_compare.script" {out.push(m);}
        }
        let count=self.u32(group+64)? as usize;if count>128{return Err("Invalid planning module group count".into());}
        let array=self.ptr(group+72)?;
        for i in 0..count {self.planning_modules(self.ptr(array+8*i)?,seen,out)?;}
        Ok(())
    }
    /// Read only the schedule fields used by cupTours.make_group_result.
    /// Shared by campaign planning and the active tactical fixture reader.
    fn cup_group_progress(&self,association:usize,table:usize,round:usize,
        teams:&[crate::live_fixture::Club],setup:&[crate::live_fixture::Club;2])
        ->Result<Option<crate::manager_motivation::CupGroup>> {
        use crate::{cup_group::{Schedule,Game},roster::Value};
        let fields=self.object(round)?;
        let Some(&group)=fields.get("group") else{return Ok(None);};
        let integer=|node,min:f64,max:f64|->Result<usize>{let n=self.number(node)?;
            if !n.is_finite() || n.fract()!=0. || !(min..=max).contains(&n) {return Err("Invalid native cup group size or round".into());}
            Ok(n as usize)};
        let current_round=integer(group,0.,127.)?;
        let mut group_size=4;
        if let Some(&setup)=self.object(association)?.get("setup") {
            group_size=integer(self.field(setup,"group_teams")?,2.,64.)?;
        }
        if let Some(&size)=self.object(table)?.get("group_size") {group_size=integer(size,2.,64.)?;}
        if teams.is_empty() || teams.len()>4096 {return Err("Invalid native cup group team count".into());}
        let ids=setup.each_ref().map(|c|teams.iter().position(|t|t==c));
        let fixture=[ids[0].ok_or("Group home club missing")? as u32,ids[1].ok_or("Group away club missing")? as u32];
        let rounds_node=self.field(table,"round")?;
        let mut rounds=vec![];
        // Odd-sized groups use group1 to recover the first-round bye, even
        // before that round has been played. Future scores are not included.
        let last=current_round.max(usize::from(group_size%2==1));
        for i in 0..=last {
            let node=self.field(rounds_node,&format!("group{i}"))?;
            let list=self.members(self.field(node,"list")?)?;
            if list.len()>4096 {return Err("Native group round exceeds capture bounds".into());}
            let mut games=Vec::with_capacity(list.len());
            for (_,game) in list {
                let fields=self.object(game)?;
                let pair=self.roster_value(*fields.get("team").ok_or("Missing native group pair")?,0,&mut 16)?;
                let Value::Vector(pair)=pair else{return Err("Invalid native group pair".into());};
                if pair.len()!=2 || pair.iter().any(|n|!n.is_finite() || n.fract()!=0. || *n<0. || *n>=teams.len() as f32) {
                    return Err("Invalid native group team index".into());
                }
                let score=fields.get("score0").map(|n|self.roster_value(*n,0,&mut 16)).transpose()?;
                let score=match score {
                    None|Some(Value::Null)=>None,
                    Some(Value::Vector(v)) if v.is_empty()=>None,
                    Some(Value::Vector(v)) if v.len()==2=>Some([v[0],v[1]]),
                    _=>return Err("Invalid native group score".into()),
                };
                games.push(Game{teams:[pair[0] as u32,pair[1] as u32],score});
            }
            rounds.push(games);
        }
        Schedule{team_count:teams.len() as u32,group_size:group_size as u32,current_round,rounds}.progress(fixture).map(Some)
    }
    fn planning_weather_inputs(&self,modules:&BTreeMap<String,usize>,home_node:usize,fixture:&crate::planning_fixture::Facts)
        ->Result<crate::startup_weather::Captured> {
        use crate::roster::Value;
        let campaign=self.globals(*modules.get("script\\def\\campaign\\campaign.script").ok_or("Missing campaign module")?)?;
        let config=*campaign.get("config").ok_or("Missing campaign configuration")?;
        if self.optional_flag(config,"hotseat")? {return Err("Hotseat weather-title remapping is not captured for startup replay".into());}
        let home=fixture.raw.setup[0].clone();let mut budget=20000;
        let mut team=vec![];
        if let Some(&node)=self.object(home_node)?.get("weather_preset") {team.push(("weather_preset".into(),self.roster_value(node,0,&mut budget)?));}
        let globals=self.globals(*modules.get("script\\def\\region\\team_info.script").ok_or("Missing native team-info module")?)?;
        let mods=*globals.get("mod_list2").ok_or("Missing resolved country modifications")?;
        let country_mod=match self.u32(mods+16)? {
            0=>None,16|32=>self.object(mods)?.get(&home.country).copied(),
            _=>return Err("Unsupported resolved country-modification container".into()),
        };
        let modification=if let Some(node)=country_mod {
            if self.u32(node+16)?==0 {Some(Value::Null)}else{
                let fields=self.object(node)?;let mut projected=vec![];
                for key in ["weather","weather_preset"] {if let Some(&value)=fields.get(key) {
                    projected.push((key.into(),self.roster_value(value,0,&mut budget)?));
                }}
                Some(Value::Object(projected))
            }
        }else{None};
        let captured=crate::startup_weather::Captured{competition:fixture.raw.competition.clone(),date:fixture.raw.date,home:home.clone(),
            stored_weather:fixture.weather.map(|w|w.as_str().into()),input:crate::startup_weather::Input{country:home.country,month:fixture.raw.date.month,
                team:Value::Object(team),modification,finals_override:false,default_only:false}};
        captured.validate(fixture)?;Ok(captured)
    }
    fn planning_fixture(&self,modules:&BTreeMap<String,usize>,participants:&[crate::live_fixture::Club;2],hint:&str)
        ->Result<(crate::planning_fixture::Facts,Result<crate::startup_weather::Captured>)> {
        use crate::{live_fixture::{Club,Date,Raw,Cup,Row},roster::Value};
        let globals=self.globals(*modules.get("script\\def\\campaign\\campaign.script").ok_or("Missing native campaign module")?)?;
        let campaign=*globals.get("campaign").ok_or("Missing native campaign")?;
        let association=self.field(campaign,"association")?;
        if self.object(association)?.get("current_broadcast").is_some_and(|n|self.truth(*n).unwrap_or(true)) {
            return Err("Broadcast fixture lookup is not available before kickoff".into());
        }
        // findNextMatch takes the first schedule entry with a next_item field.
        // Do not substitute a date match or assume the profile is the home club.
        let mut pending=None;
        for (competition,item) in self.members(self.field(campaign,"schedule")?)? {
            if [16,32].contains(&self.u32(item+16)?) && self.object(item)?.contains_key("next_item") {
                pending=Some((competition,item));break;
            }
        }
        let (competition,scheduled)=pending.ok_or("No scheduled fixture is ready for planning")?;
        let current=self.field(association,"current")?;let selected=self.field(current,"match")?;
        if self.text(self.field(current,"match_id")?)?!=competition || competition!=hint
            || self.u32(selected+16)?!=self.u32(scheduled+16)? || self.ptr(selected+56)?!=self.ptr(scheduled+56)? {
            return Err("Displayed and selected scheduled fixtures disagree".into());
        }
        let read_value=|node|self.roster_value(node,0,&mut 20000);
        let identity=|team|->Result<Club>{let id=self.num(team,"id")?;
            if !id.is_finite() || id.fract()!=0. || !(0. ..=16_777_216.).contains(&id){return Err("Invalid scheduled club identity".into());}
            Ok(Club{country:self.text(self.field(team,"country")?)?,id:id as u32})};
        // cupTours' default single_def uses this campaign module's mutable
        // exports. single_def itself is not a runtime variable/global slot.
        let root=|key:&str|globals.get(key).copied().ok_or_else(||format!("Missing native campaign {key}"));
        let teams_node=match competition.as_str() {
            "main_cup"|"extra_cup"|"third_cup"=>self.field(self.field(root("continent")?,"main_cup")?,"teams")?,
            "world_club"=>self.field(self.field(root("world")?,"world_club")?,"teams")?,
            "amateur"|"third"|"second"|"first"|"premier"|"prestige"|"national"=>self.field(root("player_country")?,"teams")?,
            _=>return Err("Scheduled competition is unsupported before kickoff".into()),
        };
        let team_nodes=self.members(teams_node)?;
        let teams=team_nodes.iter().map(|(_,n)|identity(*n)).collect::<Result<Vec<_>>>()?;
        let Value::Vector(pair)=read_value(self.field(scheduled,"next_item")?)? else{return Err("Missing scheduled participant pair".into());};
        if pair.len()!=2 || pair.iter().any(|n|!n.is_finite() || n.fract()!=0. || *n<0. || *n as usize>=teams.len()) {return Err("Invalid scheduled participant pair".into());}
        let setup=[teams[pair[0] as usize].clone(),teams[pair[1] as usize].clone()];
        let home_node=team_nodes[pair[0] as usize].1;
        let date_node=self.field(scheduled,"date")?;
        let date=Date::from_native(&read_value(date_node)?)?;
        let match_tour=read_value(self.field(scheduled,"tour")?)?;
        let cup=if crate::cup_fixture::family(&competition).is_ok() {
            let table=self.field(association,&competition)?;
            let rounds=self.members(self.field(table,"round")?)?.into_iter().map(|(_,r)|Ok((read_value(self.field(r,"tour")?)?,r)))
                .collect::<Result<Vec<_>>>()?.into_iter().filter(|(tour,_)|*tour==match_tour).collect::<Vec<_>>();
            if rounds.len()!=1{return Err("Scheduled match does not identify one native cup round".into());}
            let round=rounds[0].1;let count=self.num(round,"part_count")?;
            if count.fract()!=0. || !(1. ..=2.).contains(&count){return Err("Invalid native cup leg count".into());}
            let start_date=self.field(self.field(round,"start")?,"date")?;self.members(date_node)?;self.members(start_date)?;
            let start_date_shared=self.u32(date_node+16)?==self.u32(start_date+16)? && self.ptr(date_node+56)?==self.ptr(start_date+56)?;
            let teams=self.members(self.field(table,"teams")?)?.into_iter().map(|(_,t)|identity(t)).collect::<Result<Vec<_>>>()?;
            let rows=self.members(self.field(round,"list")?)?.into_iter().map(|(_,r)|->Result<Row>{
                let Value::Vector(pair)=read_value(self.field(r,"team")?)? else{return Err("Missing native cup pair".into());};
                if pair.len()!=2 || pair.iter().any(|n|!n.is_finite() || n.fract()!=0. || !(-1. ..=16_777_216.).contains(n)){return Err("Invalid native cup pair".into());}
                let fields=self.object(r)?;
                let score0=match fields.get("score0").map(|n|read_value(*n)).transpose()? {
                    None|Some(Value::Null)=>None,Some(Value::Vector(v)) if v.is_empty()=>None,
                    Some(Value::Vector(v)) if v.len()==2 && v.iter().all(|n|n.is_finite() && *n>=0. && n.fract()==0. && *n<=1_000_000.)=>Some([v[0],v[1]]),
                    _=>return Err("Invalid native cup prior score".into()),
                };
                let date=fields.get("date").map(|n|Date::from_native(&read_value(*n)?)).transpose()?;
                Ok(Row{teams:[pair[0] as i32,pair[1] as i32],score0,date})
            }).collect::<Result<Vec<_>>>()?;
            Some(Cup{group_progress:self.cup_group_progress(association,table,round,&teams,&setup)?,round:rounds[0].0.clone(),part_count:count as u8,away_goals:self.optional_flag(table,"away_goal")?,
                group:self.object(round)?.contains_key("group"),start_date_shared,teams,rows})
        }else{None};
        let weather=self.object(scheduled)?.get("weather").map(|n|read_value(*n)).transpose()?;
        let facts=crate::planning_fixture::Facts::capture(Raw{competition,match_tour,date,setup,cup},weather.as_ref(),participants)?;
        let startup_weather=self.planning_weather_inputs(modules,home_node,&facts);
        Ok((facts,startup_weather))
    }
    fn campaign_match_active(&self,data:usize)->Result<bool> {
        let retained=self.field(data,"match")?;
        if self.u32(retained+16)?==0 {return Ok(campaign_match_is_active(false,None));}
        let fields=self.object(retained)?;
        let step=fields.get("step").map(|&node|self.text(node)).transpose()?;
        Ok(campaign_match_is_active(true,step.as_deref()))
    }
    fn halftime_manager_facts(&self,pid:u32,modules:&BTreeMap<String,usize>,c:&crate::discipline::Captured,side:usize)
        ->Result<crate::manager_motivation::HumanFacts> {
        use crate::roster::Value;
        let inputs=self.preparation_manager_inputs(pid)?;let m=&inputs.manager;
        let abilities=m.member("ability");let mut levels=[0;4];
        for (i,key) in ["yell","inspire","relax","important"].iter().enumerate(){
            let rank=abilities.and_then(|a|a.member(key)).map(Value::number).transpose()?.unwrap_or(0.);
            if !rank.is_finite()||rank<0.||rank.fract()!=0.{return Err("Invalid captured manager ability".into());}
            levels[i]=rank.min(3.) as u8;
        }
        let globals=self.globals(*modules.get("script\\def\\campaign\\campaign.script").ok_or("Missing campaign module")?)?;
        let config=*globals.get("config").ok_or("Missing manager config")?;
        let national_team=c.game.teams[side].national_team;
        let number=|v:Option<&Value>|->Result<f32>{v.map(Value::number).transpose().map(|v|v.unwrap_or(0.))};
        let resources=if national_team {number(m.member("rep"))? as f64}else{
            match m.member("reputation"){Some(Value::Vector(v)) if v.len()>1=>1000.,Some(Value::Vector(v))=>v.first().copied().unwrap_or(0.) as f64,_=>return Err("Missing manager fame".into())}
        };
        Ok(crate::manager_motivation::HumanFacts{eligible:!self.optional_flag(config,"hotseat")?,
            competition:c.restarts[side].roster.as_ref().and_then(|r|r.match_id.clone()).ok_or("Missing halftime competition")?,
            halftime:true,national_team,levels,resources,
            important_used:number(m.member("motivating").and_then(|v|v.member(if national_team {"important_nation"}else{"important"})))?!=0.,
            already_applied:inputs.team_motivation.as_ref().is_some_and(Value::truthy),
            difficult_start:c.game.difficult_start,easy_start:c.game.easy_start})
    }
    fn planning_snapshot(&self,pid:u32)->Result<crate::planning_capture::Snapshot> {
        use crate::roster::Value;
        let root=self.ptr(self.base+0x66ffc0+624)?;let mut modules=BTreeMap::new();
        self.modules(root,&mut BTreeSet::new(),&mut modules)?;
        let global=self.globals(*modules.get("script\\globals.script").ok_or("Campaign not loaded")?)?;
        let data=*global.get("dataRef").ok_or("Campaign data unavailable")?;
        if ![16,32].contains(&self.u32(data+16)?) {return Err("Load your campaign and open Squad > Opponent before reading preparation".into());}
        if self.campaign_match_active(data)? {return Err("A tactical match is active; use live kickoff or move advice".into());}
        let manager_node=self.field(data,"player")?;
        let profile_team=self.field(manager_node,"team")?;
        let identity=|node|->Result<crate::live_fixture::Club>{let id=self.num(node,"id")?;
            if !id.is_finite() || id<0. || id.fract()!=0. || id>u32::MAX as f64{return Err("Invalid planning club ID".into());}
            Ok(crate::live_fixture::Club{country:self.text(self.field(node,"country")?)?,id:id as u32})};
        let profile=identity(profile_team)?;
        let mut candidates=vec![];self.planning_modules(root,&mut BTreeSet::new(),&mut candidates)?;
        let mut active=vec![];
        for module in candidates {
            let vars=self.globals(module)?;let Some(&view)=vars.get("view") else{continue;};
            if ![16,32].contains(&self.u32(view+16)?){continue;}
            let view=self.object(view)?;let Some(&field)=view.get("field") else{continue;};
            if ![16,32].contains(&self.u32(field+16)?){continue;}
            let fields=self.object(field)?;let (Some(&team),Some(&opponent))=(fields.get("team"),fields.get("team2")) else{continue;};
            if ![16,32].contains(&self.u32(team+16)?) || ![16,32].contains(&self.u32(opponent+16)?){continue;}
            if identity(team)?==profile {active.push((team,opponent,field));}
        }
        if active.len()!=1 {return Err("Open Squad > Opponent with exactly one visible comparison before reading preparation".into());}
        let (team,opponent,field)=active[0];let mut budget=100_000;
        let mut capture=|node|->Result<Value>{
            let mut fields=vec![];
            for (key,value) in self.members(node)? {
                if key=="list" {
                    let players=self.members(value)?.into_iter().map(|(_,p)|
                        crate::field_player::capture_campaign_player_fields(self.members(p)?,|v|self.roster_value(v,0,&mut budget))
                            .map(|p|(String::new(),p))).collect::<Result<Vec<_>>>()?;
                    fields.push((key,Value::Object(players)));
                }else if crate::planning_capture::TEAM_FIELDS.contains(&key.as_str())
                    || crate::planning_capture::TEAM_DECISION_FIELDS.contains(&key.as_str()) {
                    fields.push((key,self.roster_value(value,0,&mut budget)?));
                }
            }
            Ok(Value::Object(fields))
        };
        let teams=[capture(team)?,capture(opponent)?];
        let date_node=self.field(self.field(self.field(data,"campaign")?,"calendar")?,"world")?;
        let date=crate::live_fixture::Date::from_native(&self.roster_value(date_node,0,&mut budget)?)?;
        let manager_fields=self.preparation_manager_fields(manager_node,&mut budget)?;
        let competition_hint=self.text(self.field(field,"match_id")?)?;
        let participants=[identity(team)?,identity(opponent)?];
        let (fixture,fixture_warning,startup_weather,mut startup_warning)=match self.planning_fixture(&modules,&participants,&competition_hint) {
            Ok((facts,Ok(weather)))=>(Some(facts),None,Some(weather),None),
            Ok((facts,Err(error)))=>(Some(facts),None,None,Some(error)),
            Err(error)=>(None,Some(error),None,None),
        };
        let startup_notes=match self.planning_repair_notes(&modules,data) {
            Ok(notes)=>Some(notes),
            Err(error)=>{startup_warning=Some(match startup_warning {Some(previous)=>format!("{previous}; {error}"),None=>error});None},
        };
        let startup_network=match self.planning_network() {
            Ok(network)=>Some(network),
            Err(error)=>{startup_warning=Some(match startup_warning {Some(previous)=>format!("{previous}; {error}"),None=>error});None},
        };
        let startup_host=match self.planning_host_commands() {
            Ok(host)=>Some(host),
            Err(error)=>{startup_warning=Some(match startup_warning {Some(previous)=>format!("{previous}; {error}"),None=>error});None},
        };
        let campaign=self.globals(*modules.get("script\\def\\campaign\\campaign.script").ok_or("Missing campaign module")?)?;
        let config=self.object(*campaign.get("config").ok_or("Missing campaign configuration")?)?;
        let mut settings=vec![];
        for &key in crate::planning_capture::MATCH_SETTING_FIELDS {
            if let Some(&node)=config.get(key){settings.push((key.into(),self.roster_value(node,0,&mut budget)?));}
        }
        let result=crate::planning_capture::Snapshot{match_settings:Some(Value::Object(settings)),decision_inputs_version:1,global_generator:Some(self.global_generator()?),startup_weather,startup_notes,startup_network,startup_host,startup_warning,process_id:pid,date,competition_hint,profile,teams,manager:Some(Value::Object(manager_fields)),fixture,fixture_warning};
        result.validate()?;Ok(result)
    }
    fn preparation_manager_fields(&self,manager_node:usize,budget:&mut usize)->Result<Vec<(String,crate::roster::Value)>> {
        let mut manager_fields=vec![];
        for key in ["name","surname","ability_seed","managerLevel","managerExp","coach","rep","gold","reputation"] {
            let node=self.field(manager_node,key)?;
            manager_fields.push((key.into(),self.roster_value(node,0,budget)?));
        }
        let manager_members=self.object(manager_node)?;
        for key in crate::planning_capture::MANAGER_DECISION_FIELDS {
            if let Some(&node)=manager_members.get(*key) {
                manager_fields.push(((*key).into(),self.roster_value(node,0,budget)?));
            }
        }
        Ok(manager_fields)
    }
    fn preparation_manager_inputs(&self,pid:u32)->Result<crate::planning_capture::ManagerInputs> {
        let root=self.ptr(self.base+0x66ffc0+624)?;let mut modules=BTreeMap::new();
        self.modules(root,&mut BTreeSet::new(),&mut modules)?;
        let globals=self.globals(*modules.get("script\\globals.script").ok_or("Campaign not loaded")?)?;
        let data=*globals.get("dataRef").ok_or("Campaign data unavailable")?;
        let manager_node=self.field(data,"player")?;let team=self.field(manager_node,"team")?;
        let id=self.num(team,"id")?;
        if !id.is_finite() || id<0. || id.fract()!=0. || id>u32::MAX as f64 {return Err("Invalid manager club identity".into());}
        let profile=crate::live_fixture::Club{country:self.text(self.field(team,"country")?)?,id:id as u32};
        let mut budget=20_000;
        let manager=crate::roster::Value::Object(self.preparation_manager_fields(manager_node,&mut budget)?);
        let team_motivation=self.object(team)?.get("motivation").map(|&node|self.roster_value(node,0,&mut budget)).transpose()?;
        Ok(crate::planning_capture::ManagerInputs{process_id:pid,profile,
            match_active:self.campaign_match_active(data)?,manager,team_motivation})
    }
    fn planning_repair_notes(&self,modules:&BTreeMap<String,usize>,data:usize)->Result<crate::startup_notes::Captured> {
        let flag=self.num(data,"is_single")?;
        if ![0.,1.].contains(&flag) {return Err("Invalid startup single-campaign flag".into());}
        let is_single=flag==1.;
        let (pending_trauma,pending_card)=if is_single {
            let module=*modules.get("script\\def\\notes\\analysis.script").ok_or("Startup repair-notes module unavailable")?;
            let globals=self.globals(module)?;
            let notes=*globals.get("singleData").ok_or("Startup repair-notes state unavailable")?;
            let end=self.field(self.field(self.field(notes,"footballers")?,"newbies")?,"endUp")?;
            (self.members(self.field(end,"trauma")?)?.len(),self.members(self.field(end,"card")?)?.len())
        }else{(0,0)};
        let captured=crate::startup_notes::Captured{is_single,pending_trauma,pending_card};captured.validate()?;Ok(captured)
    }
    fn scheduled_planning(&self,pid:u32)->Result<crate::scheduled_startup::LiveCapture>{
        use crate::{roster::Value,scheduled_startup::{Inputs,Route,Music,LiveCapture}};
        let planning=self.planning_snapshot(pid)?;
        let root=self.ptr(self.base+0x66ffc0+624)?;let mut modules=BTreeMap::new();
        self.modules(root,&mut BTreeSet::new(),&mut modules)?;
        let vars=|name:&str|->Result<BTreeMap<String,usize>>{self.globals(*modules.get(name).ok_or_else(||format!("Missing startup module {name}"))?)};
        let globals=vars("script\\globals.script")?;
        // Follow the application's actual screen instance, rather than a
        // same-named cached resource. The first-open route has an extra
        // setup_matchInfo inside campaign.setup.backup_formation.
        let app=self.ptr(self.base+0x66ffc0+664)?;
        let app_vars=self.globals(app)?;
        let screen=*app_vars.get("mainSingle").ok_or("Missing campaign screen")?;
        if self.u32(screen+16)?!=0x140000{return Err("Unsupported campaign screen reference".into());}
        let screen_vars=self.globals(self.ptr(self.ptr(screen+40)?+264)?)?;
        let view=*screen_vars.get("view").ok_or("Missing campaign view")?;
        if self.u32(view+16)?!=0x10000{return Err("Unsupported campaign view reference".into());}
        let view_vars=self.globals(self.ptr(view+40)?)?;
        let preparation=*view_vars.get("match_preparing").ok_or("Missing match preparation dialog")?;
        if self.u32(preparation+16)?!=0x10000{return Err("Unsupported preparation dialog reference".into());}
        let preparation_vars=self.globals(self.ptr(preparation+40)?)?;
        let dialog=*preparation_vars.get("dialog").ok_or("Missing match preparation dialog state")?;
        let preparation_open=self.optional_flag(dialog,"visible")?;
        // Returning from match selection marks save_dirty even with unchanged squads.
        // On the supported one-chance route it does not alter startup draws;
        // the live pending-save case is retained in startup-v2-prospective-c.
        for key in ["save_locked","debug_mode"] {
            if globals.get(key).map(|&n|self.number(n)).transpose()?.unwrap_or(0.)!=0. {
                return Err("Save the current career, then return to Squad > Opponent before predicting kickoff".into());
            }
        }
        let campaign=vars("script\\def\\campaign\\campaign.script")?;
        let config=*campaign.get("config").ok_or("Missing startup configuration")?;
        if self.optional_flag(config,"hotseat")? {
            return Err("Scheduled kickoff prediction requires a single-player career".into());
        }
        let save_before_play=self.optional_flag(config,"one_chance")?;
        if !save_before_play && globals.get("save_dirty").map(|&n|self.number(n)).transpose()?.unwrap_or(0.)!=0. {
            return Err("Save the current career before predicting kickoff; a pending autosave can change the startup rolls".into());
        }
        if campaign.get("campaign_dirty").map(|&n|self.number(n)).transpose()?.unwrap_or(0.)!=0. {
            return Err("Save the current career before predicting kickoff".into());
        }
        let mut budget=20_000;
        let clubs=self.roster_value(*campaign.get("play_team").ok_or("Missing controlled clubs")?,0,&mut budget)?;
        let Value::Vector(clubs)=clubs else{return Err("Unsupported controlled-club startup list".into());};
        let controlled_clubs=clubs.into_iter().map(|n|if n.is_finite()&&n>=0.&&n.fract()==0.{Ok(n as u32)}else{Err("Invalid controlled-club ID".to_string())}).collect::<Result<Vec<_>>>()?;
        let home=planning.fixture.as_ref().ok_or("Missing scheduled home club")?.raw.setup[0].clone();
        let mut candidates=vec![];self.planning_modules(root,&mut BTreeSet::new(),&mut candidates)?;
        let mut stadium=None;
        for module in candidates {
            let vars=self.globals(module)?;let Some(&view)=vars.get("view")else{continue};
            if ![16,32].contains(&self.u32(view+16)?){continue;}
            let fields=self.object(view)?;let Some(&field)=fields.get("field")else{continue};
            if ![16,32].contains(&self.u32(field+16)?){continue;}
            let teams=self.object(field)?;
            for key in ["team","team2"]{
                let Some(&team)=teams.get(key)else{continue};
                if ![16,32].contains(&self.u32(team+16)?){continue;}
                if self.num(team,"id")?==home.id as f64&&self.text(self.field(team,"country")?)?==home.country {
                    let n=self.num(team,"stadiumLevel")?;
                    if n.fract()!=0.||!(0. ..=10.).contains(&n){return Err("Unsupported home stadium level".into());}
                    stadium=Some(n as u8);
                }
            }
        }
        // setup_stadiumLevel uses the owner's actual facility level at home,
        // rather than the club object's NPC stadiumLevel projection.
        if home==planning.profile {
            let owner=self.field(*campaign.get("campaign").ok_or("Missing campaign")?,"player")?;
            let n=self.num(self.field(owner,"fans")?,"stadiumLevel")?;
            if n.fract()!=0.||!(0. ..=10.).contains(&n){return Err("Unsupported home stadium level".into());}
            stadium=Some(n as u8);
        }
        let info=vars("script\\def\\region\\team_info.script")?;
        let mut modifications=BTreeMap::new();
        for (country,node) in self.members(*info.get("mod_list2").ok_or("Missing referee modifications")?)?{
            if self.u32(node+16)?==0 {modifications.insert(country,Value::Null);continue;}
            let fields=self.object(node)?;
            let face=fields.get("face").map(|&n|self.roster_value(n,0,&mut budget)).transpose()?;
            modifications.insert(country,Value::Object(face.map(|v|vec![("face".into(),v)]).unwrap_or_default()));
        }
        // The active application's imported music instance is authoritative;
        // another loaded resource with the same script name may be inactive.
        if self.u32(app+168)?<=2{return Err("Missing application music instance".into());}
        let music=self.ptr(self.ptr(app+176)?+16)?;let music=self.globals(music)?;
        let required=|key:&str|->Result<usize>{music.get(key).copied().ok_or_else(||format!("Missing music state {key}"))};
        let history=self.members(required("history")?)?.into_iter().map(|(group,n)|Ok(crate::startup_rng::MusicEntry{group,id:self.text(n)?})).collect::<Result<Vec<_>>>()?;
        if history.len()>10{return Err("Unsupported music history".into());}
        let timer=required("next_pos")?;
        if self.u32(timer+16)?!=0x1f0000{return Err("Unsupported music timer layout".into());}
        let timer=self.ptr(timer+40)?;
        let double=|at:usize|->Result<f64>{Ok(f64::from_le_bytes(self.read(at,8)?.try_into().unwrap()))};
        let random_timer=self.number(required("active")?)?!=0.&&self.number(required("repeat_mode")?)?==0.;
        if random_timer&&(self.number(required("start_event")?)?!=0.||double(timer+32)?<=0.) {
            return Err("A music callback is pending; refresh the kickoff forecast once playback settles".into());
        }
        let remaining=(double(timer+16)?-double(timer+8)?)/double(timer+32)?.max(0.000001);
        let music=Music{history,remaining,random_timer};
        let inputs=Inputs{route:Route::SquadOpponent,controlled_clubs,save_before_play,preparation_open,stadium_level:stadium.ok_or("Missing home stadium input")?,
            referee:crate::startup_referee::Input{modifications},banners:crate::startup_banners::Input{
                language:self.text(*globals.get("language").ok_or("Missing game language")?)?,..Default::default()}};
        if planning.global_generator.as_ref()!=Some(&self.global_generator()?){return Err("Startup RNG changed during capture; refresh the kickoff forecast".into());}
        let capture=LiveCapture{planning,inputs,music};capture.lifetime()?;Ok(capture)
    }
    fn planning_network(&self)->Result<crate::startup_network::Captured> {
        let root=self.base+0x670540;let old=self.ptr(self.base+0x670610)?;
        let old_handler_references=if old==0 {None}else{Some(self.u32(old)? as i32)};
        let nodes=[self.ptr(root+176)?,self.ptr(root+184)?];
        let mut peers=[None,None];
        for side in 0..2 {
            let peer=nodes[side];
            if peer!=0 && self.ptr(peer)?==self.base+0x580b48 {
                peers[side]=Some(crate::startup_network::Peer{flags:self.u32(peer+16)?,task_count:self.u32(peer+176)? as usize,
                    entry_count:self.u32(peer+40)? as usize,lobby_present:self.ptr(peer+24)?!=0,
                    script_handles:[self.ptr(peer+112)?!=0,self.ptr(peer+120)?!=0]});
            }
        }
        let captured=crate::startup_network::Captured{direct_mode_vtable:self.ptr(root)?==self.base+0x580598,
            peers_present:[nodes[0]!=0,nodes[1]!=0],old_handler_references,peers};
        captured.validate()?;Ok(captured)
    }
    fn planning_host_commands(&self)->Result<crate::startup_host::Captured> {
        let app=self.base+0x66ffc0;
        let queue=|offset:usize|->Result<Vec<u32>> {
            let count=self.u32(app+offset)? as usize;
            if count>4096 {return Err("Invalid startup host-command count".into());}
            let array=self.ptr(app+offset+8)?;
            (0..count).map(|i|self.u32(self.ptr(array+i*8)?+8)).collect()
        };
        let captured=crate::startup_host::Captured{storage:queue(32)?,other:queue(48)?};captured.validate()?;Ok(captured)
    }
    fn globals(&self, m: usize) -> Result<BTreeMap<String, usize>> {
        Ok(self
            .entries(self.u32(m + 136)? as usize, self.ptr(m + 144)?)?
            .into_iter()
            .collect())
    }
    fn contact_context(
        &self,
        modules: &BTreeMap<String, usize>,
        state: usize,
        info: usize,
        turn_info: Option<usize>,
    ) -> Result<crate::discipline::Captured> {
        use crate::discipline::{Captured, Context, Player, Restart, Team};
        let campaign_globals = self.globals(
            *modules
                .get("script\\def\\campaign\\campaign.script")
                .ok_or("Native campaign module is unavailable")?,
        )?;
        let config = *campaign_globals
            .get("config")
            .ok_or("Native campaign config is unavailable")?;
        let limited_formation =
            self.truth(config)? && self.optional_flag(config, "limited_formation")?;
        // Build-guarded transfer_config import57 is nation_skill_def. This is
        // resolved game data, including DLC/runtime overrides, not a country list.
        let transfer = *modules
            .get("script\\campaign\\transfer_config.script")
            .ok_or("Native transfer config is unavailable")?;
        let imported = self.ptr(transfer + 160)? + 57 * 72;
        let reference = self.ptr(imported + 32)?;
        let nation_skills = if reference != 0 {
            self.roster_value(reference, 0, &mut 50000)?
        } else {
            let kind = self.u32(imported)?;
            if !matches!(kind, 8192 | 327680) {
                return Err("Invalid native nation skill definition".into());
            }
            self.roster_table(kind, self.ptr(imported + 24)?, &mut 50000)?
        };
        let game_type = self.field(info, "game_type")?;
        let injury_limit = self
            .table_number(game_type, "trauma_max")?
            .map(|v| -> Result<u32> {
                if v.fract() != 0. || !(0. ..=1000.).contains(&v) {
                    return Err("Invalid native injury limit".into());
                }
                Ok(v as u32)
            })
            .transpose()?;
        let turn = self.num(state, "ball_team_turn")?;
        if turn.fract() != 0. || !(-1. ..=1.).contains(&turn) {
            return Err("Invalid native possession turn".into());
        }
        let mut game = Context {
            duration: self.num(state, "duration")? as f32,
            action_duration: self.num(state, "action_duration")? as f32,
            ball_team_turn: turn as i8,
            injuries_enabled: self
                .table_number(game_type, "enable_trauma")?
                .ok_or("Missing native injury setting")?
                != 0.,
            gain_class_exp: Some(
                self.table_number(game_type, "gain_class_exp")?
                    .unwrap_or(0.) as f32,
            ),
            injury_limit,
            easy_start: self.optional_flag(info, "easy_start")?,
            difficult_start: self.optional_flag(info, "difficult_start")?,
            ..Default::default()
        };
        if let Some(n) = self.object(info)?.get("goal") {
            if self.u32(n + 16)? != 0 {
                game.objective = Some(self.text(self.field(*n, "id")?)?);
            }
        }
        if let Some(n) = turn_info {
            if [16, 32].contains(&self.u32(n + 16)?) {
                game.force_foul = self.optional_number(n, "debug_violation")? != 0.;
                game.force_injury = self.optional_number(n, "debug_trauma")? != 0.;
                let card = self.optional_number(n, "debug_card")?;
                if card.fract() != 0. || !(0. ..=2.).contains(&card) {
                    return Err("Invalid native forced card".into());
                }
                game.force_card = card as u8;
            }
        }
        let action = self.globals(
            *modules
                .get("script\\tactic\\def\\action.script")
                .ok_or("No native action module")?,
        )?;
        if let Some(event) = action.get("tutorial_event") {
            if [16, 32].contains(&self.u32(event + 16)?) {
                let foul = self.optional_number(*event, "viol")?;
                let injury = self.optional_number(*event, "trauma")?;
                let offside = self.optional_number(*event, "offside")?;
                if [foul, injury, offside]
                    .iter()
                    .any(|v| v.fract() != 0. || !(-1. ..=1.).contains(v))
                {
                    return Err("Unsupported native tutorial contact override".into());
                }
                game.tutorial_foul = foul as i8;
                game.tutorial_injury = injury as i8;
                game.tutorial_offside = offside as i8;
                game.tutorial_delay_exempt = self.object(*event)?.get("id")
                    .map(|id| self.text(*id)).transpose()?.as_deref()==Some("license");
            }
        }
        let mut players = BTreeMap::new();
        let mut restarts: [Restart; 2] = Default::default();
        let campaign_scoring = self
            .table_text(game_type, "score_method")?
            .ok_or("Missing native scoring method")?
            == "campaign";
        let match_id = if campaign_scoring {
            self.text(self.field(info, "match_id")?)?
        } else {
            String::new()
        };
        // Runtime objects share their member array across references. Team IDs
        // change with the playing direction; setup_team0 retains original home.
        let original_home = self.field(state, "setup_team0")?;
        if ![16, 32].contains(&self.u32(original_home + 16)?) {
            return Err("Unsupported native home team identity".into());
        }
        let home_members = self.ptr(original_home + 56)?;
        let campaign_penalty = if campaign_scoring {
            if let Some(&p) = campaign_globals.get("campaign") {
                if self.truth(p)? {
                    let club = self.field(self.field(p, "player")?, "team")?;
                    let stats = if let Some(&v) = self.object(p)?.get("penalti_stat") {
                        if self.truth(v)? {
                            Some(self.roster_value(v, 0, &mut 50000)?)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    Some((self.ptr(club + 56)?, stats))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        for ti in 0..2usize {
            let t = self.field(state, &format!("team{ti}"))?;
            let anger_rate = crate::sporting_anger::rate(
                campaign_scoring,
                &match_id,
                self.ptr(t + 56)? == home_members,
            )?;
            let owner = self.field(t, "player")?;
            let campaign = self.field(owner, "team")?;
            let campaign_members = self.ptr(campaign + 56)?;
            let mut recovered = 0u32;
            let mut injuries = BTreeSet::new();
            let campaign_list = self.members(self.field(campaign, "list")?)?;
            for (index, (_, n)) in campaign_list.iter().enumerate() {
                if self.optional_flag(*n, "trauma_recover")? {
                    recovered += 1;
                }
                if self.optional_flag(*n, "trauma")? {
                    injuries.insert(index);
                }
            }
            let staff = self.object(campaign)?.get("trainers").copied();
            let bonus = |key: &str| -> Result<f32> {
                let rank = if let Some(n) = staff {
                    self.optional_number(n, key)?
                } else {
                    0.
                };
                if rank.fract() != 0. || !(0. ..=10.).contains(&rank) {
                    return Err("Invalid native medical staff rank".into());
                }
                crate::discipline::staff_bonus(key, rank as usize)
            };
            let mut team = Team {
                profile: self.optional_flag(owner, "profile")?,
                human_local_uncontrolled: self.optional_flag(owner, "human")?
                    && self.optional_flag(owner, "local")?
                    && !self.optional_flag(owner, "control")?,
                injury_recovery_count: recovered,
                trauma_age: self.optional_number(campaign, "trauma_age")? as f32,
                ironman: self.optional_flag(campaign, "config_ironman")?,
                national_team: self.optional_flag(campaign, "national_team")?,
                instant_energy: self.optional_flag(campaign, "config_instant_energy")?,
                remaining_days: self.optional_number(campaign, "rdays")? as f32,
                medic_bonus: bonus("medic")?,
                massagist_bonus: bonus("massagist")?,
                ..Default::default()
            };
            for (_, n) in self.members(self.field(t, "list")?)? {
                let slot = self.num(n, "id")?;
                let manage = self.num(n, "manage_id")?;
                let card = self.num(n, "card")?;
                if slot.fract() != 0.
                    || !(0. ..=10.).contains(&slot)
                    || manage.fract() != 0.
                    || !(0. ..=4095.).contains(&manage)
                    || card.fract() != 0.
                    || !(0. ..=2.).contains(&card)
                {
                    return Err("Invalid native contact player identity".into());
                }
                let injured = self.optional_flag(n, "trauma")?;
                if injured {
                    injuries.insert(manage as usize);
                }
                let tree = self.field(n, "tree")?;
                let perk = |key: &str| -> Result<bool> {
                    if self.u32(tree + 16)? == 0 {
                        Ok(false)
                    } else {
                        Ok(self.table_number(tree, key)?.unwrap_or(0.) != 0.)
                    }
                };
                let patch = self.members(self.field(n, "patch")?)?;
                let mut control = false;
                for (_, p) in patch {
                    let id = self.text(self.field(p, "id")?)?;
                    if id == "control" || id == "strong_control" {
                        control = true;
                    }
                }
                let skill = self.field(n, "skill")?;
                let id = ti as u32 * 100 + slot as u32 + 1;
                let recovery = campaign_list
                    .get(manage as usize)
                    .map(|(_, p)| self.optional_number(*p, "trauma_recover"))
                    .transpose()?
                    .unwrap_or(0.) as f32;
                players.insert(
                    id,
                    Player {
                        ability_state: None,
                        pressing_cache_known: false,
                        id,
                        team: ti as u8,
                        position: self.position(self.field(n, "p")?)?,
                        energy: self.num(n, "energy")? as f32,
                        card_risk: self.num(n, "card0")? as f32,
                        card: card as u8,
                        action_violation: self.num(n, "action_viol")? as f32,
                        stamina_card: perk("card")?,
                        stamina_trauma: perk("trauma")?,
                        control_patch: control,
                        rainbow_feint: self.optional_flag(skill, "atr")?,
                        cannon_shot: self.optional_flag(skill, "cnk")?,
                        centre_forward: self.text(self.field(n, "class")?)? == "cf",
                        injured,
                        recovery_days: recovery,
                        unavailable: self.num(n, "on")? == 0.,
                        offside: self.optional_flag(n, "offside")?,
                        reject_ball: self.optional_flag(n, "reject_ball")?,
                        role: Some(self.text(self.field(n, "role")?)?),
                        action_energy: Some(self.optional_number(n, "action_energy")? as f32),
                        energy_bonus: self.optional_number(n, "energy_bonus")? as f32,
                        skill_baseline: Some({
                            let nation = self.field(n, "nation_skill")?;
                            let b = crate::skill_state::Baseline {
                                before_weather: if [16, 32].contains(&self.u32(nation + 16)?)
                                    && self.optional_flag(nation, "special")?
                                {
                                    self.num(info, "genius_factor")? as f32
                                } else {
                                    0.
                                },
                                potential_bonus: self.num(n, "potential_bonus")? as f32,
                            };
                            b.validate()?;
                            b
                        }),
                        movement_blocked: false,
                        pressing_move_energy: 0.,
                        capture_bonus: {
                            let nation = self.field(n, "nation_skill")?;
                            if [16, 32].contains(&self.u32(nation + 16)?)
                                && self.optional_flag(nation, "capture")?
                            {
                                // strong_capture.effect.v0 = 30; base.param is in hundredths.
                                (self.num(self.field(self.field(n, "base")?, "param")?, "atak")?
                                    as f32
                                    * 0.3) as f64
                                    * 100.
                            } else {
                                0.
                            }
                        },
                        luck_bonus: self.optional_number(n, "luck_bonus")? as i32,
                        sporting_anger: Some({
                            let bonus = self.num(n, "luck_dur_bonus")?;
                            if bonus.fract() != 0. || !(-1000. ..=1000.).contains(&bonus) {
                                return Err("Invalid native Motivation duration bonus".into());
                            }
                            let s = crate::sporting_anger::State {
                                progress: self.num(n, "luck")? as f32,
                                factor: self.num(n, "luck_factor")? as f32,
                                rate: anger_rate,
                                duration_bonus: bonus as i32,
                                energy_loss: self.num(n, "luck_energy_loss")? as f32,
                            };
                            s.validate()?;
                            s
                        }),
                        weak_skill: self.optional_number(n, "weak_skill")? as i32,
                        is_presser: false,
                        wall: false,
                        base_attributes: Some({
                            let param = self.field(self.field(n, "base")?, "param")?;
                            [
                                self.num(param, "prec")? * 100.,
                                self.num(param, "pass")? * 100.,
                                self.num(param, "atak")? * 100.,
                                self.num(param, "cont")? * 100.,
                            ]
                        }),
                        attribute_additions: [0.; 4],
                        nutmeg_actions: 0,
                        start_position: {
                            let p0 = self.field(n, "p0")?;
                            if self.u32(p0 + 16)? == 0 { None }
                            else { Some(self.position(p0)?) }
                        },
                        attribute_model: Some({
                            let base = self.field(n, "base")?;
                            let param = self.field(base, "param")?;
                            let nation = self.field(n, "nation_skill")?;
                            let nation_flag = |key: &str| -> Result<bool> {
                                Ok([16, 32].contains(&self.u32(nation + 16)?)
                                    && self.optional_flag(nation, key)?)
                            };
                            crate::match_attributes::NativeAttributes {
                                base: [
                                    self.num(param, "prec")? * 100.,
                                    self.num(param, "pass")? * 100.,
                                    self.num(param, "atak")? * 100.,
                                    self.num(param, "cont")? * 100.,
                                ],
                                class: self.text(self.field(n, "class")?)?,
                                tier: self.num(n, "class_star")? as u8,
                                goalkeeper: self.text(self.field(n, "role")?)? == "gk",
                                team: ti as u8,
                                position: self.position(self.field(n, "p")?)?,
                                team_turn: self.optional_flag(n, "team_turn")?,
                                has_ball: self.optional_flag(n, "has_ball")?,
                                interception: self
                                    .optional_number(self.field(base, "talent")?, "intercept")?
                                    as u8,
                                universal_nation: nation_flag("universal")?,
                                strong_flank_nation: nation_flag("strong_flank")?,
                                red_cards: 0,
                            }
                        }),
                        native_patches: Some(self.attribute_patches(
                            n,
                            ti as u8,
                            self.num(info, "genius_factor")?,
                        )?),
                        enhanced_pressing: {
                            let nation = self.field(n, "nation_skill")?;
                            [16, 32].contains(&self.u32(nation + 16)?)
                                && self.optional_flag(nation, "pressing")?
                        },
                        nice_pass_nation: {
                            let nation = self.field(n, "nation_skill")?;
                            [16, 32].contains(&self.u32(nation + 16)?)
                                && self.optional_flag(nation, "nice_pass")?
                        },
                        enhanced_control: {
                            let nation = self.field(n, "nation_skill")?;
                            [16, 32].contains(&self.u32(nation + 16)?)
                                && self.optional_flag(nation, "control")?
                        },
                        nice_lofted_pass_nation: {
                            let nation = self.field(n, "nation_skill")?;
                            [16, 32].contains(&self.u32(nation + 16)?)
                                && self.optional_flag(nation, "nice_lofted_pass")?
                        },
                    },
                );
            }
            team.red_cards = crate::roster::red_card_count(&self.roster_value(
                self.field(t, "match_trace")?,
                0,
                &mut 4096,
            )?)?;
            team.injured_count = injuries.len() as u32;
            for p in players.values_mut().filter(|p| p.team == ti as u8) {
                if let Some(m) = &mut p.attribute_model {
                    m.red_cards = team.red_cards;
                }
            }
            game.teams[ti] = team;
            restarts[ti] = Restart {
                corner_cover: Some(vec![]),
                pressing: Some(vec![]),
                roster: Some(self.roster_capture(
                    t,
                    info,
                    ti,
                    limited_formation,
                    &campaign_globals,
                    &nation_skills,
                    anger_rate,
                    self.optional_flag(state,"complete")?,
                )?),
                support: Some({
                    let ident = |node, key: &str, side: usize| -> Result<u32> {
                        let slot = self.num(node, key)?;
                        if slot.fract() != 0. || !(0. ..=10.).contains(&slot) {
                            return Err(format!("Invalid native support {key}"));
                        }
                        Ok(side as u32 * 100 + slot as u32 + 1)
                    };
                    let help = self.field(t, "help")?;
                    crate::possession_support::Support {
                        help: if [16, 32].contains(&self.u32(help + 16)?) {
                            Some(crate::possession_support::Help {
                                source: ident(help, "source", ti)?,
                                target: ident(help, "target", ti)?,
                                p0: self.position(self.field(help, "p0")?)?,
                                p1: self.position(self.field(help, "p1")?)?,
                            })
                        } else {
                            None
                        },
                        block_view: self
                            .members(self.field(t, "block_view")?)?
                            .into_iter()
                            .map(|(_, v)| {
                                Ok(crate::possession_support::View {
                                    source: ident(v, "source", ti)?,
                                    target: ident(v, "target", 1 - ti)?,
                                    p0: self.position(self.field(v, "p0")?)?,
                                    p1: self.position(self.field(v, "p1")?)?,
                                    ball: self.position(self.field(v, "ball")?)?,
                                })
                            })
                            .collect::<Result<Vec<_>>>()?,
                    }
                }),
                throw_in: self.optional_flag(t, "out_kick")?,
                corner: self.optional_flag(t, "corner_kick")?,
                free_kick: self.optional_flag(t, "breach_kick")?,
                goal_kick: self.optional_flag(t, "gate_kick")?,
                trick_used: Some({
                    let used = self.num(t, "trick_used")?;
                    if used.fract() != 0. || !(0. ..=1000000.).contains(&used) {
                        return Err("Invalid native AM feint counter".into());
                    }
                    used as u32
                }),
                capture_gk_used: Some(self.num(t, "capture_gk_used")? != 0.),
                turns_remaining: self.num(t, "turn")? as f32,
                ball_slot: self.num(t, "ball")? as i32,
                first_move: self.optional_flag(t, "first_move")?,
                setup: Some({
                    let slot = self.num(t, "ball0")?;
                    if slot.fract() != 0. || !(0. ..=10.).contains(&slot) {
                        return Err("Invalid native kickoff selector".into());
                    }
                    crate::arrangements::Setup {
                        kickoff_slot: slot as u8,
                        initial_team: {
                            let initial = self.num(state, "init_ball")?;
                            if ![0., 1.].contains(&initial) {
                                return Err("Invalid native initial kickoff team".into());
                            }
                            initial as u8
                        },
                    }
                }),
                phase: None,
                penalty_statistics_known: true,
                penalty_statistics: campaign_penalty
                    .as_ref()
                    .filter(|(members, _)| campaign_members == *members)
                    .and_then(|(_, stats)| stats.clone()),
                field_counters: Some(crate::roster::Value::Object(
                    [
                        "kick_count",
                        "corner_count",
                        "strong_kick_count",
                        "bonus_kick",
                        "own_ball_count",
                        "capture_count",
                        "save_count",
                        "violation_count",
                    ]
                    .into_iter()
                    .map(|key| {
                        Ok((
                            key.into(),
                            crate::roster::Value::Number(if key == "bonus_kick" {
                                self.optional_number(t, key)?
                            } else {
                                self.num(t, key)?
                            }),
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?,
                )),
            };
        }
        // Opposing pressing entries refer to the target's team-local slot.
        for (key, kind, kick_key) in [
            ("out", "throw_in", "team"),
            ("corner", "corner", "corner_team"),
            ("breach", "free_kick", "kick_team"),
        ] {
            let node = self.field(state, key)?;
            if ![16, 32].contains(&self.u32(node + 16)?) {
                continue;
            }
            let kick = self.num(node, kick_key)?;
            let active = self.num(node, "active_team")?;
            let count = self.num(node, "move_count")?;
            if ![0., 1.].contains(&kick)
                || ![0., 1.].contains(&active)
                || count.fract() != 0.
                || !(0. ..=1000000.).contains(&count)
            {
                return Err("Invalid native restart phase".into());
            }
            let phase = crate::arrangements::Phase {
                kind: kind.into(),
                kick_team: kick as u8,
                active_team: active as u8,
                move_count: count as u32,
                throw_range: if key == "out" {
                    let range = self.optional_number(node, "range")? as f32;
                    if range == 0. {
                        None
                    } else {
                        Some(range)
                    }
                } else {
                    None
                },
                ball: self.position(self.field(state, "ball_pos")?)?,
                wall_position: if key == "breach" {
                    let wall = self.field(node, "wall_pos")?;
                    if self.u32(wall + 16)? == 64 {
                        Some(self.position(wall)?)
                    } else {
                        None
                    }
                } else {
                    None
                },
                victim_link_id: if key == "breach" {
                    self.native_link_id(node, "victim_link_id")?
                } else {
                    None
                },
                penalty: None,
            };
            phase.validate()?;
            restarts[kick as usize].phase = Some(phase);
        }
        // A penalty uses a separate UI state, not state.breach/corner/out.
        // Capture the actual dialog participant/selection state while keeping
        // the real pitch positions and cached field attributes intact.
        if let Some(module) = modules.get("script\\ui\\tactic\\tactic.script") {
            let ui = self.globals(*module)?;
            if let Some(&obj) = ui.get("penalti1") {
                if [16, 32].contains(&self.u32(obj + 16)?) && self.optional_flag(obj, "enabled")? {
                    let team = self.num(self.field(obj, "param")?, "team")?;
                    let active = self.num(self.field(obj, "active_team")?, "id")?;
                    let step = self.num(obj, "state")?;
                    if ![0., 1.].contains(&team)
                        || ![0., 1.].contains(&active)
                        || step.fract() != 0.
                        || !(0. ..=100.).contains(&step)
                    {
                        return Err("Invalid native penalty selection state".into());
                    }
                    let participant = |key: &str| -> Result<u32> {
                        let p = self.field(obj, key)?;
                        let slot = self.num(p, "id")?;
                        let side = self.num(p, "team")?;
                        if slot.fract() != 0.
                            || !(0. ..=10.).contains(&slot)
                            || ![0., 1.].contains(&side)
                        {
                            return Err("Invalid native penalty participant".into());
                        }
                        Ok(side as u32 * 100 + slot as u32 + 1)
                    };
                    let cell = |key: &str| -> Result<Option<u8>> {
                        let Some(&value) = self.object(obj)?.get(key) else {
                            return Ok(None);
                        };
                        match self.u32(value + 16)? {
                            0 => Ok(None),
                            2 => {
                                let n = self.number(value)?;
                                if n == -1. {
                                    Ok(None)
                                } else if n.fract() == 0. && (0. ..=5.).contains(&n) {
                                    Ok(Some(n as u8))
                                } else {
                                    Err("Invalid native penalty selected cell".into())
                                }
                            }
                            _ => Err("Invalid native penalty selected-cell value".into()),
                        }
                    };
                    let phase = crate::arrangements::Phase {
                        kind: "penalty".into(),
                        kick_team: team as u8,
                        active_team: active as u8,
                        move_count: step as u32,
                        throw_range: None,
                        ball: self.position(self.field(state, "ball_pos")?)?,
                        wall_position: None,
                        victim_link_id: self
                            .native_link_id(self.field(obj, "param")?, "link_id")?,
                        penalty: Some(crate::arrangements::Penalty {
                            taker: participant("fw_man")?,
                            keeper: participant("gk_man")?,
                            kick_position: self.position(self.field(obj, "p0")?)?,
                            keeper_position: self.position(self.field(obj, "p1")?)?,
                            continue_mode: self.optional_flag(obj, "continue_mode")?,
                            fw_select: cell("fw_select")?,
                            gk_select: cell("gk_select")?,
                        }),
                    };
                    phase.validate()?;
                    restarts[team as usize].phase = Some(phase);
                }
            }
        }
        let mut wall_positions: [Vec<[i32; 2]>; 2] = Default::default();
        let mut wall_members: [Vec<crate::discipline::WallMember>; 2] = Default::default();
        for ti in 0..2u32 {
            let t = self.field(state, &format!("team{ti}"))?;
            for (_, record) in self.members(self.field(t, "corner_cover")?)? {
                let source = self.num(record, "source")?;
                let target = self.num(record, "target")?;
                if [source, target]
                    .iter()
                    .any(|v| v.fract() != 0. || !(0. ..=10.).contains(v))
                {
                    return Err("Invalid native corner marking slot".into());
                }
                restarts[ti as usize].corner_cover.as_mut().unwrap().push(
                    crate::restart_decisions::CoverRecord {
                        source: ti * 100 + source as u32 + 1,
                        target: (1 - ti) * 100 + target as u32 + 1,
                        p0: self.position(self.field(record, "p0")?)?,
                        p1: self.position(self.field(record, "p1")?)?,
                    },
                );
            }
            for (_, pr) in self.members(self.field(t, "pressing")?)? {
                let mut pressing_source = None;
                if let Some(&source) = self.object(pr)?.get("source") {
                    let slot = match self.u32(source + 16)? {
                        0 => None,
                        2 => Some(self.number(source)?),
                        16 | 32 => Some(self.num(source, "id")?),
                        _ => return Err("Unsupported native pressing source".into()),
                    };
                    if let Some(slot) = slot {
                        if slot.fract() != 0. || !(0. ..=10.).contains(&slot) {
                            return Err("Invalid native pressing source".into());
                        }
                        if let Some(p) = players.get_mut(&(ti * 100 + slot as u32 + 1)) {
                            p.is_presser = true;
                        }
                        pressing_source = Some(ti * 100 + slot as u32 + 1);
                    }
                }
                let target = self.num(pr, "target")?;
                if target.fract() != 0. || !(0. ..=10.).contains(&target) {
                    return Err("Invalid pressing target".into());
                }
                let id = (1 - ti) * 100 + target as u32 + 1;
                restarts[ti as usize]
                    .pressing
                    .as_mut()
                    .unwrap()
                    .push(crate::pressing::Record {
                        source: pressing_source,
                        target: id,
                        p0: self.position(self.field(pr, "p0")?)?,
                        p1: self.position(self.field(pr, "p1")?)?,
                        ball: self.position(self.field(pr, "ball")?)?,
                        title: self.text(self.field(pr, "title")?)?,
                        move_energy: self.optional_number(pr, "move_energy")? as f32,
                    });
                if let Some(p) = players.get_mut(&id) {
                    p.movement_blocked |=
                        self.text(self.field(pr, "title")?)? == "action_e_pressing";
                    p.pressing_move_energy += self.optional_number(pr, "move_energy")? as f32;
                    if let Some(patches) = &mut p.native_patches {
                        for patch in patches
                            .iter_mut()
                            .filter(|p| p.id == "pressing_target" && p.source == pressing_source)
                        {
                            patch.pressing_move_energy =
                                self.optional_number(pr, "move_energy")? as f32;
                            patch.press_ball = Some(self.position(self.field(pr, "ball")?)?);
                        }
                    }
                }
            }
            let walls = self.members(self.field(t, "breach_wall")?)?;
            for (_, wall) in &walls {
                let position = self.position(self.field(*wall, "p0")?)?;
                wall_positions[ti as usize].push(position);
                let source = self.num(*wall, "source")?;
                if source.fract() != 0. || !(0. ..=10.).contains(&source) {
                    return Err("Invalid native wall member".into());
                }
                wall_members[ti as usize].push(crate::discipline::WallMember {
                    player: ti * 100 + source as u32 + 1,
                    position,
                });
            }
            if let Some((_, wall)) = walls.first() {
                let pos = self.position(self.field(*wall, "p0")?)?;
                for p in players
                    .values_mut()
                    .filter(|p| p.team == ti as u8 && p.position == pos)
                {
                    p.wall = true;
                }
            }
        }
        // Global FloatRnd (0x1401C1830) uses the execution context's MT at
        // +200. It is independent of action.script's randomGenerator object.
        let campaign_generator = self.global_generator()?;
        let whole = |n: f64, limit: f64, label: &str| -> Result<u32> {
            if n.fract() != 0. || !(0. ..=limit).contains(&n) {
                return Err(format!("Invalid native {label}"));
            }
            Ok(n as u32)
        };
        let mut skip = [false; 2];
        let mut extra_points = [0; 2];
        for ti in 0..2 {
            let t = self.field(state, &format!("team{ti}"))?;
            skip[ti] = self.optional_flag(t, "skip")?;
            extra_points[ti] = whole(
                self.optional_number(self.field(t, "turn_trace")?, "extra_points")?,
                1000000.,
                "extra-action trace",
            )?;
        }
        let max_duration = self.num(state, "max_duration")? as f32;
        if !(0. ..=1000.).contains(&max_duration) {
            return Err("Invalid native period duration".into());
        }
        let turn_state = crate::discipline::TurnState {
            duration_base: self.num(state, "duration_base")? as f32,
            max_duration,
            duration_extra: self.num(state, "duration_extra")? as f32,
            duration_extra_locked: self.optional_flag(state, "duration_extra_locked")?,
            period: whole(self.num(state, "time_id")?, 2., "period")? as u8,
            // Installed tactic/def/param.table time.turn_actions.
            actions_per_turn: 3,
            ball_age: whole(self.num(state, "ball_age")?, 1000000., "ball age")?,
            skip,
            extra_points,
            restart_active: self.optional_flag(state, "breach")?
                || self.optional_flag(state, "corner")?
                || self.optional_flag(state, "out")?,
            terminated: self.optional_flag(state, "terminate")?,
        };
        turn_state.validate()?;
        for r in &restarts {
            whole(r.turns_remaining as f64, 1000000., "remaining actions")?;
        }
        let manual_changes_allowed = match modules.get("script\\ui\\tactic\\tactic.script") {
            Some(module) => {
                let ui = self.globals(*module)?;
                match ui.get("tactic_msg1") {
                    Some(node) if self.truth(*node)? => {
                        Some(self.optional_flag(*node, "enable_any_changes")?)
                    }
                    _ => None,
                }
            }
            None => None,
        };
        let ball_node=self.field(state,"ball_pos")?;
        let raw_ball_position=if self.u32(ball_node+16)?==0 {None}else{Some(self.position(ball_node)?)};
        let ball_position=captured_ball_position(raw_ball_position,&players,&restarts)?;
        let mut captured = Captured {
            use_wait: self
                .table_number(self.field(info, "game_type")?, "use_wait")?
                .map(|n| n != 0.),
            penalty_manager_dispatch: self.penalty_manager_dispatch,
            manual_changes_allowed,
            turn_state: Some(turn_state),
            campaign_generator,
            game,
            players,
            restarts,
            ball_hand: self.optional_flag(state, "ball_hand")?,
            ball_head: self.optional_flag(state, "ball_head")?,
            ball_reflect: {
                let node = self.field(state, "ball_reflect")?;
                match self.u32(node + 16)? {
                    0 => None,
                    64 => Some(self.position(node)?),
                    _ => return Err("Unsupported native ball-reflection marker".into()),
                }
            },
            ball_position,
            walls: wall_positions,
            wall_members,
        };
        crate::pressing::synchronize(&mut captured)?;
        Ok(captured)
    }
    fn fixture_observation(&self,modules:&BTreeMap<String,usize>,state:usize,info:usize,
        context:&crate::discipline::Captured)->Result<crate::live_fixture::Observation> {
        use crate::live_fixture::{Club,Date,Raw,Cup,Row,Observation};
        use crate::roster::Value;
        let globals=self.globals(*modules.get("script\\def\\campaign\\campaign.script").ok_or("Missing native campaign module")?)?;
        let campaign=*globals.get("campaign").ok_or("Missing native campaign")?;
        let association=self.field(campaign,"association")?;
        if self.object(association)?.get("current_broadcast").is_some_and(|node|self.truth(*node).unwrap_or(true)) {
            return Err("Broadcast fixtures need a separate native cup lookup".into());
        }
        let competition=self.text(self.field(info,"match_id")?)?;
        let current=self.field(association,"current")?;
        if self.text(self.field(current,"match_id")?)?!=competition {return Err("Native scheduled and active competitions disagree".into());}
        let scheduled=self.field(current,"match")?;let date_node=self.field(scheduled,"date")?;
        let read_value=|node|self.roster_value(node,0,&mut 10000);
        let date=Date::from_native(&read_value(date_node)?)?;
        let match_tour=read_value(self.field(scheduled,"tour")?)?;
        let identity=|team|->Result<Club>{let id=self.num(team,"id")?;
            if !id.is_finite() || id.fract()!=0. || !(0. ..=16_777_216.).contains(&id) {return Err("Invalid native fixture club identity".into());}
            Ok(Club{country:self.text(self.field(team,"country")?)?,id:id as u32})};
        let setup_club=|key|->Result<Club>{identity(self.field(self.field(self.field(state,key)?,"player")?,"team")?)};
        let setup=[setup_club("setup_team0")?,setup_club("setup_team1")?];
        let cup=if crate::cup_fixture::family(&competition).is_ok() {
            let table=self.field(association,&competition)?;
            let rounds=self.members(self.field(table,"round")?)?;
            let matching=rounds.into_iter().map(|(_,round)|Ok((read_value(self.field(round,"tour")?)?,round)))
                .collect::<Result<Vec<_>>>()?.into_iter().filter(|(tour,_)|*tour==match_tour).collect::<Vec<_>>();
            if matching.len()!=1 {return Err("Scheduled match does not identify one native cup round".into());}
            let round=matching[0].1;let count=self.num(round,"part_count")?;
            if count.fract()!=0. || !(1. ..=2.).contains(&count) {return Err("Invalid native cup leg count".into());}
            let start_date=self.field(self.field(round,"start")?,"date")?;
            // Opcode 0x101 is (share), not numeric negation. The engine tests
            // the shared date object; calendar copies are not a first-leg ID.
            self.members(date_node)?;self.members(start_date)?;
            let start_date_shared=self.u32(date_node+16)?==self.u32(start_date+16)?
                && self.ptr(date_node+56)?==self.ptr(start_date+56)?;
            let teams=self.members(self.field(table,"teams")?)?.into_iter().map(|(_,team)|identity(team)).collect::<Result<Vec<_>>>()?;
            let rows=self.members(self.field(round,"list")?)?.into_iter().map(|(_,row)|->Result<Row>{
                let pair=read_value(self.field(row,"team")?)?;
                let Value::Vector(pair)=pair else{return Err("Missing native cup pair vector".into());};
                if pair.len()!=2 || pair.iter().any(|n|!n.is_finite() || n.fract()!=0. || !(-1. ..=16_777_216.).contains(n)) {return Err("Invalid native cup pair".into());}
                let fields=self.object(row)?;
                let score0=match fields.get("score0").map(|node|read_value(*node)).transpose()? {
                    None|Some(Value::Null)=>None,
                    Some(Value::Vector(v)) if v.is_empty()=>None,
                    Some(Value::Vector(v)) if v.len()==2 && v.iter().all(|n|n.is_finite() && *n>=0. && n.fract()==0. && *n<=1_000_000.)=>Some([v[0],v[1]]),
                    _=>return Err("Invalid native saved cup score".into()),
                };
                let date=fields.get("date").map(|node|Date::from_native(&read_value(*node)?)).transpose()?;
                Ok(Row{teams:[pair[0] as i32,pair[1] as i32],score0,date})
            }).collect::<Result<Vec<_>>>()?;
            Some(Cup{group_progress:self.cup_group_progress(association,table,round,&teams,&setup)?,round:matching[0].0.clone(),part_count:count as u8,away_goals:self.optional_flag(table,"away_goal")?,
                group:self.object(round)?.contains_key("group"),start_date_shared,teams,rows})
        }else{None};
        Observation::capture(Raw{competition,match_tour,date,setup,cup},context)
    }
    fn global_generator(&self)->Result<crate::draw_forecast::Generator> {
        let root=self.ptr(self.base+0x66ffc0+624)?;
        crate::draw_forecast::Generator::from_execution_context_bytes(&self.read(root+200,2508)?)
    }
    fn read_generator(&self, node: usize) -> Result<crate::draw_forecast::Generator> {
        if self.u32(node + 16)? != 2359296 {
            return Err("Unexpected draw generator type".into());
        }
        let b = self.read(self.ptr(node + 40)?, 2512)?;
        let word = |offset: usize| u32::from_le_bytes(b[offset..offset + 4].try_into().unwrap());
        let generator = crate::draw_forecast::Generator {
            seed: word(4),
            index: word(8),
            cursor: word(2508) as usize,
            words: b[12..2508]
                .chunks_exact(4)
                .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
                .collect(),
        };
        generator.validate()?;
        Ok(generator)
    }
    fn penalty_readout(
        &self,
        modules: &BTreeMap<String, usize>,
        state: usize,
    ) -> Result<Option<crate::penalty_advice::State>> {
        let Some(module) = modules.get("script\\ui\\tactic\\tactic.script") else {
            return Ok(None);
        };
        let ui = self.globals(*module)?;
        for (key, shootout) in [("penalti2", true), ("penalti1", false)] {
            let Some(&obj) = ui.get(key) else { continue };
            if ![16, 32].contains(&self.u32(obj + 16)?)
                || !self.optional_flag(obj, if shootout { "active" } else { "enabled" })?
            {
                continue;
            }
            let participant = |key: &str| -> Result<u32> {
                let p = self.field(obj, key)?;
                let slot = self.num(p, "id")?;
                let team = self.num(p, "team")?;
                if slot.fract() != 0. || !(0. ..=10.).contains(&slot) || ![0., 1.].contains(&team) {
                    return Err("Invalid penalty participant".into());
                }
                Ok(team as u32 * 100 + slot as u32 + 1)
            };
            if !shootout && ![16, 32].contains(&self.u32(self.field(obj, "param")? + 16)?) {
                continue;
            }
            let taker = participant("fw_man")?;
            let keeper = participant("gk_man")?;
            let cell = |key: &str| -> Result<Option<u8>> {
                let Some(&n) = self.object(obj)?.get(key) else {
                    return Ok(None);
                };
                if self.u32(n + 16)? == 0 {
                    return Ok(None);
                }
                let v = self.number(n)?;
                if v == -1. {
                    return Ok(None);
                }
                if v.fract() != 0. || !(0. ..=5.).contains(&v) {
                    return Err("Invalid penalty target".into());
                }
                Ok(Some(v as u8))
            };
            let step = self.num(obj, "state")?;
            let active = self.num(self.field(obj, "active_team")?, "id")?;
            if step.fract() != 0. || !(0. ..=5.).contains(&step) || ![0., 1.].contains(&active) {
                return Err("Invalid penalty stage".into());
            }
            let mut ai_teams = [false; 2];
            for (i, v) in ai_teams.iter_mut().enumerate() {
                let team = self.field(state, &format!("team{i}"))?;
                if let Some(&logic) = self.object(team)?.get("logic_state") {
                    if [16, 32].contains(&self.u32(logic + 16)?) {
                        *v = self.optional_flag(logic, "auto")?;
                    }
                }
            }
            let ai_generator = modules
                .get("script\\tactic\\def\\ai\\logic_state.script")
                .and_then(|m| self.globals(*m).ok())
                .and_then(|g| g.get("rgen").copied())
                .and_then(|n| self.read_generator(n).ok());
            let home = self.num(self.field(state, "setup_team0")?, "id")?;
            if ![0., 1.].contains(&home) {
                return Err("Invalid original home team".into());
            }
            let mut scores = None;
            let mut markers = None;
            let mut round = 1;
            let mut sudden_death = false;
            if shootout {
                let score = self.roster_vector(self.field(obj, "score")?)?;
                if score.len() != 2
                    || score
                        .iter()
                        .any(|v| !v.is_finite() || *v < 0. || v.fract() != 0.)
                {
                    return Err("Invalid shootout score".into());
                }
                scores = Some([score[0] as u32, score[1] as u32]);
                let panel = self.field(obj, "tablo_panel")?;
                let native_round = self.num(panel, "kick")?;
                if native_round.fract() != 0. || !(1. ..=10000.).contains(&native_round) {
                    return Err("Invalid shootout round".into());
                }
                round = native_round as u32;
                sudden_death = self.num(obj, "mode")? == 1.;
                let teams = self.field(panel, "team")?;
                let mut m: [Vec<u8>; 2] = Default::default();
                for i in 0..2 {
                    for v in self.roster_vector(self.field(teams, &i.to_string())?)? {
                        if ![0., 1., 2.].contains(&v) {
                            return Err("Invalid shootout marker".into());
                        }
                        m[i].push(v as u8);
                    }
                }
                markers = Some(m);
            }
            let readout = crate::penalty_advice::State {
                shootout,
                stage: if shootout && self.num(obj, "mode")? == 2. {
                    5
                } else {
                    step as u8
                },
                kick_team: (taker / 100) as u8,
                active_team: active as u8,
                taker,
                keeper,
                shooter_cell: cell("fw_select")?,
                keeper_cell: cell("gk_select")?,
                blocked: self.optional_flag(obj, "continue_mode")?,
                ai_teams,
                ai_generator,
                select_weights: self
                    .penalty_manager_dispatch
                    .map(|_| crate::penalty_advice::native_weights()),
                home_team: home as u8,
                scores,
                markers,
                round,
                sudden_death,
            };
            readout.validate()?;
            return Ok(Some(readout));
        }
        Ok(None)
    }
    fn draw_snapshot(
        &self,
        modules: &BTreeMap<String, usize>,
        state: usize,
        info: usize,
    ) -> Result<crate::draw_forecast::Snapshot> {
        use crate::draw_forecast::Snapshot;
        let action = self.globals(
            *modules
                .get("script\\tactic\\def\\action.script")
                .ok_or("Draw module unavailable")?,
        )?;
        let node = *action.get("rgen").ok_or("Draw generator unavailable")?;
        let generator = self.read_generator(node)?;
        let n = self.field(state, "rng")?;
        if self.u32(n + 16)? != 64 || self.u32(n + 24)? != 80 {
            return Err("Unexpected balanced RNG history".into());
        }
        let mut history = vec![];
        for c in self.read(self.ptr(n + 32)?, 80)?.chunks_exact(4) {
            let v = f32::from_le_bytes(c.try_into().unwrap());
            if !v.is_finite() || v.fract() != 0. {
                return Err("Invalid balanced draw history".into());
            }
            history.push(v as i32);
        }
        let mut human = [false; 2];
        let mut warnings = vec![];
        for team in 0..2 {
            let t = self.field(state, &format!("team{team}"))?;
            let profile = self.field(self.field(t, "player")?, "profile")?;
            human[team] = match self.u32(profile + 16)? {
                0 => false,
                2 => self.number(profile)? != 0.,
                _ => true,
            };
            for (_, p) in self.members(self.field(t, "list")?)? {
                if !self.members(self.field(p, "patch")?)?.is_empty() {
                    warnings.push(format!("{} has play-specific overrides; displayed draws can differ from the generator replay.",self.text(self.field(p,"name")?)?));
                }
            }
        }
        let low = self.num(info, "low_random")?;
        if low.fract() != 0. || !(0. ..=3.).contains(&low) {
            return Err("Unsupported draw mode".into());
        }
        let snapshot = Snapshot {
            generator,
            history,
            balanced: self.num(info, "even_rng")? != 0.,
            low_random: low as u8,
            human,
            warnings,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }
    fn native_ai_action(&self, action:usize)->Result<crate::native_ai_runtime::Action> {
        use crate::native_ai_runtime::{Action,Command};
        let value=self.num(action,"v")? as f32;
        let list=self.field(action,"list")?;
        let members=if self.u32(list+16)?==0 {vec![]} else {self.members(list)?};
        if members.len()>256 {return Err("Native AI continuation is too large".into());}
        let mut commands=Vec::with_capacity(members.len());
        for (_,n) in members {
            let fields=self.object(n)?;
            // Native queues include a select-player command whose item has
            // type="select" and no action id. It is a placement/taker choice,
            // not a Play; decode it before reading the ordinary item.id.
            let select = fields.get("item").map(|&item| -> Result<bool> {
                let fields = self.object(item)?;
                let Some(&kind) = fields.get("type") else { return Ok(false) };
                if self.u32(kind+16)? == 0 { return Ok(false) }
                Ok(self.text(kind)?=="select")
            }).transpose()?.unwrap_or(false);
            let command=if select {
                let player=self.field(n,"param")?;
                let side=self.num(player,"team")?;
                let slot=self.num(player,"id")?;
                if side.fract()!=0. || !(0. ..=1.).contains(&side) || slot.fract()!=0. || !(0. ..=10.).contains(&slot) {
                    return Err("Invalid native AI selection identity".into());
                }
                Command::Place {player:side as u32*100+slot as u32+1,target:self.position(self.field(n,"p")?)?}
            } else if let Some(&item)=fields.get("item") {
                let native_id=self.text(self.field(item,"id")?)?;
                if native_id.is_empty() || native_id.len()>80 {return Err("Invalid native AI action identifier".into());}
                Command::Play {native_id,origin:self.position(self.field(n,"p")?)?,target:self.position(self.field(n,"p1")?)?,
                    via:fields.get("p2").map(|p|self.position(*p)).transpose()?}
            } else if let Some(&player)=fields.get("param") {
                let side=self.num(player,"team")?;
                let slot=self.num(player,"id")?;
                if side.fract()!=0. || !(0. ..=1.).contains(&side) || slot.fract()!=0. || !(0. ..=10.).contains(&slot) {
                    return Err("Invalid native AI placement identity".into());
                }
                Command::Place {player:side as u32*100+slot as u32+1,target:self.position(self.field(n,"p")?)?}
            } else if fields.contains_key("p") && fields.contains_key("p1") {
                Command::Mark {origin:self.position(self.field(n,"p")?)?,target:self.position(self.field(n,"p1")?)?}
            } else {return Err("Unsupported native AI continuation command".into());};
            commands.push(command);
        }
        Ok(Action{value,commands})
    }
    fn native_ai_snapshot(&self, modules: &BTreeMap<String, usize>, state: usize) -> Result<crate::native_ai::Snapshot> {
        // The manager audit uses the same script.c000 SHA-256 as the AI
        // source port. Some(false) is a verified archive whose penalty-manager
        // hook is disabled; None is an unknown archive, not a known policy.
        if self.penalty_manager_dispatch.is_none() {
            return Err("Native AI rules do not match the source-audited game script archive".into());
        }
        let module = modules.get("script\\tactic\\def\\ai\\logic_state.script").ok_or("Native AI module unavailable")?;
        let globals = self.globals(*module)?;
        let node = *globals.get("rgen").ok_or("Private native AI generator unavailable")?;
        let generator = self.read_generator(node)?;
        let mut warnings=vec![];
        let mut teams = [crate::native_ai::TeamSnapshot::default(), crate::native_ai::TeamSnapshot::default()];
        for (side, snapshot) in teams.iter_mut().enumerate() {
            let team = self.field(state, &format!("team{side}"))?;
            let Some(&logic) = self.object(team)?.get("logic_state") else { continue; };
            let kind=self.u32(logic+16)?;
            if kind==0 {continue;}
            if ![16,32].contains(&kind) {warnings.push(format!("Team {side}: unsupported native AI state type"));continue;}
            snapshot.automatic = self.optional_flag(logic,"auto")?;
            snapshot.armed = self.optional_flag(logic,"armed")?;
            let fields=self.object(logic)?;
            if let Some(&idea)=fields.get("idea") {
                match self.u32(idea+16)? {
                    0=>(),
                    2 if self.number(idea)?==0.=>(),
                    4|8|1024=>snapshot.idea=Some(self.text(idea)?),
                    _=>warnings.push(format!("Team {side}: unsupported native AI memory value")),
                }
            }
            if let Some(&action) = fields.get("action") {
                if [16,32].contains(&self.u32(action+16)?) {
                    snapshot.selected_value = self.num(action,"v").ok().map(|v| v as f32).filter(|v| v.is_finite());
                    if let Some(&list) = self.object(action)?.get("list") {
                        snapshot.sequence_length = self.members(list).ok().map(|v|v.len());
                    }
                    match self.native_ai_action(action) {
                        Ok(action)=>snapshot.action=Some(action),
                        Err(e)=>warnings.push(format!("Team {side}: {e}")),
                    }
                } else if self.u32(action+16)?!=0 {warnings.push(format!("Team {side}: unsupported selected AI action"));}
            }
        }
        let after = self.read_generator(node)?;
        if generator.index != after.index || generator.cursor != after.cursor || generator.words != after.words {
            return Err("Native AI RNG changed while reading; retry at a stable planning turn".into());
        }
        let snapshot=crate::native_ai::Snapshot { generator, teams, continuation_complete:warnings.is_empty(),warnings };
        snapshot.validate()?;
        Ok(snapshot)
    }
    fn terminal_readout(&self, modules: &BTreeMap<String, usize>, state: usize, info: usize) -> Result<TerminalReadout> {
        use crate::roster::Value;
        let mut budget = 100000;
        let fields = |node: usize, keys: &[&str], budget: &mut usize| -> Result<Value> {
            let native = self.object(node)?;
            Ok(Value::Object(keys.iter().filter_map(|key| native.get(*key).map(|n| (*key, *n)))
                .map(|(key, n)| Ok((key.to_string(), self.roster_value(n, 0, budget)?)))
                .collect::<Result<_>>()?))
        };
        let transfer = *modules.get("script\\campaign\\transfer_config.script").ok_or("Missing transfer config")?;
        let imported = self.ptr(transfer + 160)? + 57 * 72;
        let reference = self.ptr(imported + 32)?;
        let nations = if reference != 0 { self.roster_value(reference, 0, &mut budget)? }
            else {
                let kind = self.u32(imported)?;
                if !matches!(kind, 8192 | 327680) { return Err("Invalid native nation skill definition".into()); }
                self.roster_table(kind, self.ptr(imported + 24)?, &mut budget)?
            };
        let mut teams = Vec::new();
        for side in 0..2 {
            let team = self.field(state, &format!("team{side}"))?;
            let campaign = self.field(self.field(team, "player")?, "team")?;
            let identities = |key| -> Result<Vec<_>> {
                self.members(self.field(team, key)?)?.iter().map(|(_, n)|
                    self.roster_identity(*n, side, self.num(info, "genius_factor")?, &nations)).collect()
            };
            teams.push(TerminalTeam {
                field_fields: fields(team, &["score", "turn", "ball", "ball0", "first_move", "skip",
                    "match_trace", "turn_trace", "kick_count", "corner_count", "strong_kick_count",
                    "own_ball_count", "capture_count", "save_count", "violation_count"], &mut budget)?,
                campaign_fields: fields(campaign, &["name", "country", "order", "replacement",
                    "rdays", "trauma_age", "last_match", "motivation"], &mut budget)?,
                campaign_players: self.members(self.field(campaign, "list")?)?.iter().map(|(_, n)|
                    crate::field_player::capture_campaign_player_fields(self.members(*n)?, |v|
                        self.roster_value(v, 0, &mut budget))).collect::<Result<_>>()?,
                active: identities("list")?, changed: identities("changed_list")?, disabled: identities("disabled_list")?,
                statistics: self.roster_statistics(team, &mut budget)?,
            });
        }
        let campaign_generator = self.global_generator()?;
        let generator = |module: &str| -> Result<_> {
            let globals = self.globals(*modules.get(module).ok_or("Missing native generator module")?)?;
            self.read_generator(*globals.get("rgen").ok_or("Missing native generator")?)
        };
        Ok(TerminalReadout { teams, campaign_generator,
            action_generator: generator("script\\tactic\\def\\action.script")?,
            ai_generator: generator("script\\tactic\\def\\ai\\logic_state.script")?,
            state_fields: fields(state, &["complete", "terminate", "time_id", "duration", "duration_base",
                "duration_extra", "duration_extra_locked", "max_duration", "ball_team_turn", "ball_age",
                "ball_pos", "ball_hand", "ball_head", "ball_reflect", "breach"], &mut budget)? })
    }
    fn snapshot(&self, pid: u32, include_ended: bool) -> Result<LiveMatch> {
        let mut modules = BTreeMap::new();
        self.modules(
            self.ptr(self.base + 0x66ffc0 + 624)?,
            &mut BTreeSet::new(),
            &mut modules,
        )?;
        let global = self.globals(
            *modules
                .get("script\\globals.script")
                .ok_or("The campaign is still loading")?,
        )?;
        let data = *global
            .get("dataRef")
            .ok_or("Campaign data is unavailable")?;
        let live = self.field(data, "match")?;
        self.members(live)?;
        let vars = self.globals(
            *modules
                .get("script\\tactic\\def\\field_action.script")
                .ok_or("No tactical match is loaded")?,
        )?;
        let state = *vars.get("state").ok_or("No tactical match state")?;
        let info = self.field(state, "matchInfo")?;
        self.members(info)?;
        let weather = self.text(self.field(info, "weather")?)?;
        let genius_factor = self.num(info, "genius_factor")?;
        if !["normal", "rain", "snow", "hot"].contains(&weather.as_str()) {
            return Err("Unsupported match weather".into());
        }
        let mut zero_energy_fallback = false;
        let stamp = [
            self.num(state, "change_id")?,
            self.num(state, "time_id")?,
            self.num(state, "duration")?,
            self.num(state, "ball_team_turn")?,
        ];
        let penalty_readout = self.penalty_readout(&modules, state)?;
        let halftime=self.num(state,"time_id")?==1. && self.num(state,"terminate")?!=0.
            && self.campaign_match_active(data)?;
        if !include_ended && penalty_readout.is_none()
            && !halftime
            && (self.num(state, "complete")? != 0.0 || self.num(state, "terminate")? != 0.0)
        {
            return Err("This match has ended. Open an active match at a planning turn.".into());
        }
        let mut players = vec![];
        let mut ball = None;
        for team in 0..2u8 {
            let t = self.field(state, &format!("team{team}"))?;
            let wall_sources: Vec<_> = self
                .members(self.field(t, "breach_wall")?)?
                .into_iter()
                .map(|(_, w)| self.num(w, "source"))
                .collect::<Result<_>>()?;
            let list = self.members(self.field(t, "list")?)?;
            if list.len() > 11 {
                return Err("Unexpected active team size".into());
            }
            for (_, p) in list {
                let pos = self.position(self.field(p, "p")?)?;
                let thrower = self.optional_flag(t, "out_kick")?
                    && [-1, 7].contains(&pos[1])
                    && (0..12).contains(&pos[0]);
                if (!(0..12).contains(&pos[0]) || !(0..7).contains(&pos[1])) && !thrower {
                    continue;
                }
                let slot = self.num(p, "id")?;
                let gift = self.num(p, "genius")?;
                if !(0.0..=10.0).contains(&slot)
                    || slot.fract() != 0.0
                    || !(0.0..=5.0).contains(&gift)
                    || gift.fract() != 0.0
                    || self.num(p, "team")? != team as f64
                {
                    return Err("Invalid active match player identity".into());
                }
                let id = team as u32 * 100 + slot as u32 + 1;
                let raw = self.text(self.field(p, "class")?)?.to_uppercase();
                let star = self.num(p, "class_star")?;
                let class = if star == 0.0 {
                    "?".into()
                } else if star == 1.0 {
                    match raw.as_str() {
                        "GK" => "G",
                        "DF" => "D",
                        "MF" => "M",
                        "FW" => "F",
                        _ => return Err("Inconsistent basic player class".into()),
                    }
                    .into()
                } else {
                    raw.clone()
                };
                let param = self.field(p, "param")?;
                let energy = self.num(p, "energy")?;
                let max_energy = self.num(p, "max_energy")?;
                let fatigue = crate::play_calculator::energy_factor(energy);
                let mut attributes = [0.; 4];
                for (i, key) in ["prec", "pass", "atak", "cont"].iter().enumerate() {
                    attributes[i] = if fatigue > 0. {
                        (self.num(param, key)? * 100.)
                            / (fatigue * crate::play_calculator::weather_factor(&weather, i))
                    } else {
                        zero_energy_fallback = true;
                        self.num(self.field(self.field(p, "base")?, "param")?, key)? * 100.
                    };
                }
                if self.num(p, "has_ball")? != 0.0 {
                    if ball.replace(id).is_some() {
                        return Err(
                            "Possession changed during the read. Retry at a planning turn.".into(),
                        );
                    }
                }
                let mut abilities = BTreeMap::new();
                let catalog = crate::field_player::ability_catalog();
                for field in ["skill", "talent"] {
                    let map = self.object(self.field(p, field)?)?;
                    for (_, short, id) in catalog.iter().filter(|(kind, _, _)| *kind == field) {
                        if let Some(n) = map.get(*short) {
                            let level = self.number(*n)?;
                            if level > 0. && level <= 10. {
                                let entry = abilities.entry(id.to_string()).or_insert(0);
                                *entry = (*entry).max(level as u8);
                            }
                        }
                    }
                }
                // action_skill already includes nationality, focus and active patches.
                // Keep the nationality part separate to recompute snow for edited energy.
                let skill_before_weather = {
                    let n = self.field(p, "nation_skill")?;
                    let nation = if [16, 32].contains(&self.u32(n + 16)?) {
                        self.object(n)?
                    } else {
                        BTreeMap::new()
                    };
                    if let Some(n) = nation.get("special") {
                        if self.number(*n)? != 0. {
                            genius_factor
                        } else {
                            0.
                        }
                    } else {
                        0.
                    }
                };
                let initial_addition = self.num(p, "action_skill_init")?;
                let passive_addition = self.num(p, "action_skill")?;
                let patches = self.attribute_patches(p, team, genius_factor)?;
                let snow = if weather == "snow" {
                    (passive_addition - patches.iter().map(|p| p.passive_skill_delta).sum::<f64>())
                        - (initial_addition
                            - patches.iter().map(|p| p.initial_skill_delta).sum::<f64>())
                } else {
                    0.
                };
                if !(0. ..=1000.).contains(&snow) {
                    return Err("Invalid native snow skill penalty".into());
                }
                players.push(Footballer {
                    id,
                    name: self.text(self.field(p, "name")?)?,
                    team,
                    x: pos[0],
                    y: pos[1],
                    class,
                    attributes,
                    giftedness: gift as u8,
                    skill_modifiers: Some(crate::play_calculator::SkillModifiers {
                        base: self.num(p, "potential")?,
                        before_weather: skill_before_weather,
                        after_weather: self.num(p, "action_skill")? - skill_before_weather,
                        initial_only: initial_addition - passive_addition + snow,
                        snow_penalty: Some(snow),
                    }),
                    head_class_bonus_included: raw == "CF"
                        && (if team == 0 {
                            (8..=10).contains(&pos[0])
                        } else {
                            (1..=3).contains(&pos[0])
                        })
                        && (2..=4).contains(&pos[1]),
                    energy,
                    max_energy,
                    abilities,
                    class_active: true,
                    goalkeeper: Some(self.text(self.field(p, "role")?)? == "gk"),
                    post_condition_attributes: {
                        let mut correction = [0.; 4];
                        for (i, key) in ["prec", "pass", "atak", "cont"].iter().enumerate() {
                            correction[i] = ((self.num(param, key)? as f32)
                                - crate::native_math::base_attribute(
                                    attributes[i],
                                    energy,
                                    &weather,
                                    i,
                                )) as f64
                                * 100.;
                        }
                        correction
                    },
                    wall: wall_sources.contains(&slot),
                });
            }
        }
        // Restarts may place the kicker at the ball without setting has_ball.
        // This is not ordinary possession: native restart flags remain captured.
        if ball.is_none() {
            let pos = self.position(self.field(state, "ball_pos")?)?;
            for ti in 0..2u8 {
                let t = self.field(state, &format!("team{ti}"))?;
                if self.optional_flag(t, "out_kick")?
                    || self.optional_flag(t, "corner_kick")?
                    || self.optional_flag(t, "breach_kick")?
                {
                    ball = players
                        .iter()
                        .find(|p| p.team == ti && [p.x, p.y] == pos)
                        .map(|p| p.id);
                    if ball.is_some() {
                        break;
                    }
                }
            }
        }
        let captured_context = self.contact_context(&modules, state, info, vars.get("turn_info").copied());
        // obj.ball is authoritative after load_replace; cached has_ball can
        // remain false until the next update_man. Preserve the real owner even
        // while the penalty UI also retains a separate taker reference.
        let roster_owner = captured_context.as_ref().ok().and_then(crate::discipline::Captured::retained_ball_owner);
        let owner = roster_owner.or(ball).or_else(||penalty_readout.as_ref().map(|p|p.taker));
        let loose = owner.is_none();
        let ball = if let Some(id) = owner { id } else {
            let context = captured_context.as_ref().map_err(|e| format!("Loose-ball context unavailable: {e}"))?;
            if halftime {
                crate::play_calculator::halftime_actor(&players,context)?
            } else if context.restarts.iter().any(|r| r.phase.is_some()) {
                crate::play_calculator::restart_setup_actor(&players, context)?
            } else { crate::play_calculator::loose_ball_actor(&players, context)? }
        };
        let actor = players
            .iter()
            .find(|p| p.id == ball)
            .ok_or("Missing ball owner")?;
        let mut target = if loose { captured_context.as_ref().unwrap().ball_position } else { players
            .iter()
            .filter(|p| p.team == actor.team && p.id != ball)
            .min_by_key(|p| (p.x - actor.x).abs().max((p.y - actor.y).abs()))
            .map(|p| [p.x, p.y])
            .unwrap_or([actor.x, actor.y]) };
        let low = self.num(info, "low_random")?;
        let rng = if low == 3.0 {
            "reduced_plus"
        } else if low == 1.0 {
            "reduced"
        } else {
            "normal"
        }
        .into();
        let mut notices=vec!["Read-only snapshot. Energy and weather are imported separately and their penalties are removed from the input attributes, then applied once by the calculator. Other match bonuses remain included. Review positional class activation after moving specialist players.".into()];
        if loose {
            notices.push(if captured_context.as_ref().is_ok_and(|c| c.restarts.iter().any(|r| r.phase.is_some())) {
                "Restart setup is active. The selected player is an input placeholder; the captured phase retains taker selection and neither team has possession."
            } else { "Loose ball: neither team has possession. The ball stays on its captured tile; the selected player is an available actor, not a ball carrier." }.into());
        }
        if zero_energy_fallback {
            notices.push("A player has zero energy. Current effective attributes are preserved separately, including post-fatigue boosts. Hypothetical energy increases use base attributes because other pre-fatigue bonuses cannot be recovered from a zero multiplier.".into());
        }
        if low == 2. {
            notices.push("The match uses favourable-to-human RNG. This calculator shows normal independent-roll estimates, without that extra favourable roll.".into());
        }
        if self.num(info, "even_rng")? != 0.0 {
            notices.push("This match uses balanced RNG. The calculator shows independent-roll probabilities; the captured roll history is available in Draw forecast; percentages remain independent-roll estimates.".into());
        }
        if self.u32(self.field(state, "corner")? + 16)? != 0
            || self.u32(self.field(state, "breach")? + 16)? != 0
        {
            notices.push("A set piece is active. Choose a compatible restart action; ordinary open-play forecasts do not include restart rules.".into());
        }
        let draw_snapshot = match self.draw_snapshot(&modules, state, info) {
            Ok(s) => Some(s),
            Err(e) => {
                notices.push(format!("Draw state unavailable: {e}"));
                None
            }
        };
        let contact_context =
            match captured_context {
                Ok(context) => Some(context),
                Err(e) => {
                    notices.push(format!("Native contact context unavailable: {e}"));
                    None
                }
            };
        if contact_context.as_ref().is_some_and(|c| {
            c.restarts
                .iter()
                .any(|r| r.phase.as_ref().is_some_and(|p| p.kind == "penalty"))
        }) {
            notices.push(if contact_context.as_ref().is_some_and(crate::penalties::attack_ready) {
                "Penalty aiming is active. Select a target cell in the restart panel; evaluation stops before the opponent chooses."
            } else if contact_context.as_ref().is_some_and(crate::penalties::choice_ready) {
                "Goalkeeper penalty selection is active. The captured shot and generator determine the kick and restart."
            } else {
                "Penalty selection is active. Penalty state is incomplete or a participant needs replacement; refresh after resolving it in the game."
            }.into());
        }
        let throwin = contact_context
            .as_ref()
            .is_some_and(|c| c.restarts[actor.team as usize].throw_in);
        let corner = contact_context
            .as_ref()
            .is_some_and(|c| c.restarts[actor.team as usize].corner);
        let olympic = corner
            && actor
                .abilities
                .get("skill_corner_maple")
                .copied()
                .unwrap_or(0)
                > 0;
        let corner_cross = if corner && !olympic {
            crate::crossing::flank(actor)
        } else {
            None
        };
        if let Some((tile, _)) = corner_cross {
            target = tile;
        }
        if olympic {
            target = [if actor.team == 0 { 11 } else { 0 }, 3];
        }
        let scene = Scene {
            players,
            actor: ball,
            ball,
            target,
            action: if loose {
                "move"
            } else if throwin {
                "throwin"
            } else if olympic {
                "olympic"
            } else if corner_cross.is_some() {
                "cross"
            } else {
                "pass"
            }
            .into(),
            rng,
            weather,
            genius_factor,
            receiver: None,
        };
        if !halftime {crate::play_calculator::calculate(&scene)?;}
        let native_ai_snapshot = match self.native_ai_snapshot(&modules, state) {
            Ok(snapshot) => Some(snapshot),
            Err(e) => { notices.push(format!("Native AI audit capture unavailable: {e}")); None }
        };
        let execution_snapshot=contact_context.as_ref().and_then(|context|{
            match crate::match_execution::Snapshot::from_native_capture(context) {
                Ok(packet)=>Some(packet),
                Err(error)=>{notices.push(format!("Continuation execution state unavailable: {error}"));None},
            }
        });
        let fixture_observation=contact_context.as_ref().and_then(|context|match self.fixture_observation(&modules,state,info,context) {
            Ok(facts)=>Some(facts),Err(error)=>{notices.push(format!("Scheduled fixture facts unavailable: {error}"));None},
        });
        let terminal_readout = if include_ended
            && (self.num(state, "complete")? != 0. || self.num(state, "terminate")? != 0.) {
            Some(self.terminal_readout(&modules, state, info)?)
        } else { None };
        let fixture_epoch=match (&fixture_observation,&contact_context,&draw_snapshot) {
            (Some(fixture),Some(context),Some(draw))=>match fixture.epoch(context,draw) {
                Ok(epoch)=>Some(epoch),
                Err(error)=>{notices.push(format!("Scheduled fixture identity unavailable: {error}"));None},
            },
            _=>None,
        };
        let scheduled_fixture=match (&fixture_observation,&contact_context,&draw_snapshot) {
            (Some(fixture),Some(context),Some(draw))=>fixture.planning_summary(context,draw,&scene.weather).ok(),
            _=>None,
        };
        let after = [
            self.num(state, "change_id")?,
            self.num(state, "time_id")?,
            self.num(state, "duration")?,
            self.num(state, "ball_team_turn")?,
        ];
        if stamp != after || self.field(data, "match")? != live || self.u32(live + 16)? == 0 {
            return Err("The match changed while reading. Retry at a planning turn.".into());
        }
        let native_ball_position=(||->Result<crate::roster::Value>{
            let node=self.field(state,"ball_pos")?;
            Ok(if self.u32(node+16)?==0 {crate::roster::Value::Null}else{
                crate::roster::Value::Vector(self.position(node)?.map(|n|n as f32).to_vec())})
        })().ok();
        let halftime_advice=if halftime {
            match (&contact_context,&draw_snapshot){(Some(c),Some(d))=>{
                let side=d.human.iter().position(|h|*h).ok_or("Missing human halftime team")?;
                let facts=match self.halftime_manager_facts(pid,&modules,c,side){Ok(f)=>Some(f),Err(e)=>{notices.push(format!("Halftime manager options unavailable: {e}"));None}};
                Some(crate::halftime_advice::evaluate(&scene,c,d,facts.as_ref())?)
            },_=>return Err("Missing halftime squad capture".into())}
        }else{None};
        Ok(LiveMatch {
            halftime_advice,
            scene,
            source: format!(
                "Live match · minute {} · PID {pid}",
                (self.num(state, "duration")? + self.num(state, "duration_base")?) as u32
            ),
            notices,
            process_id: pid,
            draw_snapshot,
            contact_context,
            native_ball_position,
            execution_snapshot,
            fixture_observation,
            fixture_epoch,
            scheduled_fixture,
            match_accounting:None,
            live_review_capture:None,
            penalty_readout,
            native_ai_snapshot,
            terminal_readout,
        })
    }
}
fn find_game() -> Result<u32> {
    let h = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if h == INVALID_HANDLE_VALUE {
        return Err(error());
    }
    let h = Handle(h);
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of_val(&entry) as u32;
    let mut ok = unsafe { Process32FirstW(h.0, &mut entry) };
    let mut ids = vec![];
    while ok != 0 {
        let end = entry
            .szExeFile
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(entry.szExeFile.len());
        if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("game64.exe") {
            ids.push(entry.th32ProcessID);
        }
        ok = unsafe { Process32NextW(h.0, &mut entry) };
    }
    match ids.as_slice(){[pid]=>Ok(*pid),[]=>Err("Football, Tactics & Glory is not running. Launch it and open a match at a planning turn.".into()),_=>Err("Multiple game processes are running. Close the extra instance before reading a match.".into())}
}
pub fn read() -> Result<LiveMatch> {read_for_priority(crate::turn_search::Priority::Balanced)}
pub fn read_for_priority(priority:crate::turn_search::Priority) -> Result<LiveMatch> {
    let mut live=match read_impl(false) {
        Ok(live)=>live,
        Err(error)=>{if let Ok(mut stored)=crate::live_review::session().lock(){stored.invalidate_capture();}return Err(error);},
    };
    if let Some(previous)=live.halftime_advice.take(){
        // Forecast only after the two snapshots agree, never between reads.
        let c=live.contact_context.as_ref().ok_or("Missing halftime context")?;
        let d=live.draw_snapshot.as_ref().ok_or("Missing halftime random state")?;
        let mut advice=crate::halftime_advice::evaluate_with_opening(&live.scene,c,d,None,priority,live.native_ai_snapshot.as_ref())?;
        advice.manager_options=previous.manager_options;advice.manager_note=previous.manager_note;
        live.halftime_advice=Some(advice);
        if let Ok(mut stored)=crate::live_review::session().lock(){stored.invalidate_capture();}
        return Ok(live);
    }
    // Update after both native snapshots agree. Failed or in-flight native
    // reads cannot advance the ledger. Keep it in Rust, outside manual board
    // previews and JS number/serialization transformations.
    let observed=(||->Result<()> {
        let mut stored=crate::live_review::session().lock().map_err(|e|e.to_string())?;
        stored.invalidate_capture();
        let fixture=live.fixture_observation.as_ref().ok_or("Scheduled fixture not captured")?;
        let context=live.contact_context.as_ref().ok_or("Match squads not captured")?;
        let draw=live.draw_snapshot.as_ref().ok_or("Match random state not captured")?;
        let mut state=crate::match_ledger::accounting_state(&live.scene,draw,context)?;
        state.native_ai_snapshot=live.native_ai_snapshot.clone();state.cup=fixture.for_state(&state)?;
        let (accounting,capture)=stored.observe(live.process_id,state,fixture.clone(),
            live.execution_snapshot.is_some() && live.penalty_readout.is_none())?;
        live.match_accounting=Some(accounting);live.live_review_capture=capture;Ok(())
    })();
    if let Err(error)=observed {live.notices.push(format!("Match accounting unavailable: {error}"));}
    Ok(live)
}
/// Read-only parity capture may retain the final board after the match ends.
/// The adviser keeps rejecting ended matches through read(). All consistency
/// checks and executable guards are identical for both entry points.
pub fn read_for_parity() -> Result<LiveMatch> {
    read_impl(true)
}
fn read_impl(include_ended: bool) -> Result<LiveMatch> {
    with_reader(|r, pid| {
        let first = r.snapshot(pid, include_ended)?;
        let second = r.snapshot(pid, include_ended)?;
        matching(&first, &second)?;
        Ok(second)
    })
}
/// Observation-only path that needs neither a ball owner nor an active turn.
/// Native simulation can finish on a loose ball and dispose replacement data.
pub fn read_terminal_for_parity() -> Result<TerminalReadout> {
    with_reader(|r, _| {
        let capture = || {
            let mut modules = BTreeMap::new();
            r.modules(r.ptr(r.base + 0x66ffc0 + 624)?, &mut BTreeSet::new(), &mut modules)?;
            let globals = r.globals(*modules.get("script\\tactic\\def\\field_action.script")
                .ok_or("No tactical match is loaded")?)?;
            let state = *globals.get("state").ok_or("No tactical match state")?;
            r.terminal_readout(&modules, state, r.field(state, "matchInfo")?)
        };
        let first = capture()?;
        let second = capture()?;
        matching(&first, &second)?;
        Ok(second)
    })
}
fn matching<T: Serialize>(first: &T, second: &T) -> Result<()> {
    if serde_json::to_vec(first).map_err(|e| e.to_string())?
        != serde_json::to_vec(second).map_err(|e| e.to_string())? {
        return Err("The match changed while reading. Leave it at a stable checkpoint and retry.".into());
    }
    Ok(())
}
fn with_reader<T>(capture: impl FnOnce(&Reader, u32) -> Result<T>) -> Result<T> {
    let pid = find_game()?;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid) };
    if handle.is_null() {
        return Err(error());
    }
    let handle = Handle(handle);
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
    if snap == INVALID_HANDLE_VALUE {
        return Err(error());
    }
    let snap = Handle(snap);
    let mut module: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    module.dwSize = std::mem::size_of_val(&module) as u32;
    if unsafe { Module32FirstW(snap.0, &mut module) } == 0 {
        return Err(error());
    }
    let path_end = module
        .szExePath
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(module.szExePath.len());
    let exe_path =
        std::path::PathBuf::from(String::from_utf16_lossy(&module.szExePath[..path_end]));
    let archive = exe_path
        .parent()
        .map(|dir|dir.join("data").join("script.c000"));
    let penalty_manager_dispatch = archive.as_ref().and_then(|p|crate::manager_policy::match_for_archive(p));
    let offer_rules_verified = archive.as_ref().and_then(|p|crate::manager_policy::for_archive(p)).is_some();
    let r = Reader {
        penalty_manager_dispatch,
        offer_rules_verified,
        handle,
        base: module.modBaseAddr as usize,
        budget: std::cell::Cell::new(32 * 1024 * 1024),
    };
    if r.read(r.base, 2)? != b"MZ" {
        return Err("Unsupported game executable".into());
    }
    let pe = r.u32(r.base + 60)? as usize;
    if pe > 4096
        || r.read(r.base + pe, 4)? != b"PE\0\0"
        || r.u32(r.base + pe + 8)? != 0x6a63bdc0
        || r.u32(r.base + pe + 24 + 56)? != 0x703000
        || r.read(r.base + 0x14b1a0, 24)?
            != [
                0x48, 0x89, 0x5c, 0x24, 8, 0x48, 0x89, 0x74, 0x24, 0x10, 0x57, 0x48, 0x83, 0xec,
                0x40, 0x48, 0x8b, 0xd9, 0x48, 0x83, 0xc9, 0xff, 0x33, 0xc0,
            ]
    {
        return Err(
            "This game build is not supported by the live reader. Manual board setup is available."
                .into(),
        );
    }
    capture(&r, pid)
}

/// Read owner inputs without treating an active match as a planning screen.
pub fn read_preparation_manager_inputs()->Result<crate::planning_capture::ManagerInputs> {
    with_reader(|r,pid| {
        let first=r.preparation_manager_inputs(pid)?;let second=r.preparation_manager_inputs(pid)?;
        if serde_json::to_vec(&first).map_err(|e|e.to_string())?!=serde_json::to_vec(&second).map_err(|e|e.to_string())? {
            return Err("Manager inputs changed while reading; retry".into());
        }
        Ok(second)
    })
}
/// Stable read-only campaign planning capture. No tactical match is required.
pub fn read_scheduled_planning()->Result<crate::scheduled_startup::LiveCapture>{
    with_reader(|r,pid|{
        let first=r.scheduled_planning(pid)?;let second=r.scheduled_planning(pid)?;
        if !first.same_entry(&second)?{return Err("The startup inputs changed while reading; refresh the kickoff forecast".into());}
        Ok(second)
    })
}
pub fn read_planning()->Result<crate::planning_capture::Snapshot> {
    with_reader(|r,pid| {let first=r.planning_snapshot(pid)?;let second=r.planning_snapshot(pid)?;
        if first.virtual_binding_bytes()?!=second.virtual_binding_bytes()? {return Err("The campaign planning screen changed while reading; leave Squad > Opponent open and retry".into());}
        // Keep the latest entry stream. Unlike squad facts, an idle RNG is
        // allowed to advance; future startup prediction validates it again.
        Ok(second)})
        .map_err(|e|e.replace("Open a match and leave it at a planning turn before reading the game.",
            "Load your campaign and open Squad > Opponent before reading preparation")
            .replace("Leave a match open at a planning turn, then retry.","Leave Squad > Opponent open, then retry."))
}

#[cfg(test)]
mod position_tests {
    use super::*;
    #[test]
    fn completed_campaign_match_does_not_block_next_opponent_preparation() {
        // Observed after a 91-minute match, back on Squad > Opponent:
        // data.match is still a table, step="complete"; tactical state retains
        // complete=2, terminate=1, time_id=2. Presence alone blocked planning.
        assert!(!campaign_match_is_active(true,Some("complete")));
        assert!(!campaign_match_is_active(false,None));
        // Only the completed campaign lifecycle releases the guard. Half-time,
        // shootout, active play and unknown retained states remain protected.
        for step in [None,Some("tactic"),Some("halftime"),Some("penalty"),Some("")] {
            assert!(campaign_match_is_active(true,step));
        }
    }
    #[test]
    fn null_native_ball_scratch_uses_only_a_unique_retained_owner() {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let c=state.contact_context;let owner=c.retained_ball_owner().unwrap();
        assert_eq!(captured_ball_position(None,&c.players,&c.restarts).unwrap(),c.players[&owner].position);
        // A defined scratch position can be stale while owned. Preserve it.
        assert_eq!(captured_ball_position(Some([4,1]),&c.players,&c.restarts).unwrap(),[4,1]);
        let mut restarts=c.restarts.clone();for r in &mut restarts {r.ball_slot=-1;}
        assert!(captured_ball_position(None,&c.players,&restarts).is_err());
        restarts[0].ball_slot=0;restarts[1].ball_slot=0;
        assert!(captured_ball_position(None,&c.players,&restarts).is_err());
        restarts[1].ball_slot=-1;let mut players=c.players.clone();players.remove(&1);
        assert!(captured_ball_position(None,&players,&restarts).is_err());
        // Ordinary loose-ball captures with an explicit location still work.
        restarts[0].ball_slot=-1;
        assert_eq!(captured_ball_position(Some([5,2]),&players,&restarts).unwrap(),[5,2]);
    }
}
impl Reader {
 fn economy_club_key(&self,node:usize)->Result<String>{Ok(format!("{}:{}",self.text(self.field(node,"country")?)?,self.num(node,"id")?))}
 fn economy_man_key(&self,node:usize)->Result<String>{Ok(format!("{:x}",self.ptr(node+56)?))}
 fn economy_fields(&self,node:usize,names:&[&str],budget:&mut usize)->Result<crate::roster::Value>{
  use crate::roster::Value;let map=self.object(node)?;let mut fields=vec![];for name in names{if let Some(value)=map.get(*name){fields.push((name.to_string(),self.roster_value(*value,0,budget)?));}}Ok(Value::Object(fields))
 }
 fn economy_player(&self,node:usize,budget:&mut usize)->Result<crate::roster::Value>{
  use crate::roster::Value;
  let mut p=self.economy_fields(node,&["name","birthday","age","level","genius","class","class_star","class2","class_exp","param","skill","tree","value","circlesRemain","placement","transfer"],budget)?;
  let fields=self.object(node)?;p.put("key",Value::Text(self.economy_man_key(node)?))?;
  for name in ["team","loan","career"]{if fields.contains_key(name){p.put(name,Value::Number(1.))?;}}
  for name in ["to_purchase","to_purchase2","to_purchase3"]{if let Some(&node)=fields.get(name){if [16,32].contains(&self.u32(node+16)?){p.put(name,Value::Text(self.economy_club_key(node)?))?;}}}
  if let Some(&node)=fields.get("purchase_param"){p.put("purchase_param",self.roster_value(node,0,budget)?)?;}
  Ok(p)
 }
 fn economy_snapshot(&self,request:&crate::transfer_forecast::Request)->Result<crate::transfer_forecast::Snapshot>{
  use crate::{roster::Value,transfer_forecast::{Snapshot,Club}};
  if !self.offer_rules_verified{return Err("Offer prediction requires the source-verified game scripts; this installed archive differs".into())}
  let root=self.ptr(self.base+0x66ffc0+624)?;let mut modules=BTreeMap::new();self.modules(root,&mut BTreeSet::new(),&mut modules)?;
  let globals=self.globals(*modules.get("script\\def\\campaign\\campaign.script").ok_or("Load a campaign before predicting transfers")?)?;
  let campaign=*globals.get("campaign").ok_or("Campaign unavailable")?;let player=self.field(campaign,"player")?;let owner=self.field(player,"team")?;
  if self.text(self.field(owner,"country")?)?!=request.owner_country||self.num(owner,"id")?!=request.owner_id as f64{return Err("Touchline and the game have different clubs loaded. Open the matching save in Touchline".into())}
  let config=*globals.get("config").ok_or("Campaign settings unavailable")?;let player_country=*globals.get("player_country").ok_or("Player country unavailable")?;let world=*globals.get("world").ok_or("World unavailable")?;
  let association=self.field(campaign,"association")?;let level_nodes=self.members(self.field(association,"levels")?)?;let mut league_ids=vec![];let mut refs=vec![];let mut budget=140_000;
  for (name,l) in level_nodes{league_ids.push(self.field(l,"id").and_then(|v|self.text(v)).unwrap_or(name));let v=self.roster_value(self.field(self.field(l,"status")?,"teamRef")?,0,&mut budget)?;let indices=match v{Value::Vector(v)=>v.into_iter().map(|v|v as usize).collect(),Value::Object(v)=>v.iter().map(|(_,v)|v.number().map(|n|n as usize)).collect::<Result<Vec<_>>>()?,_=>return Err("Unsupported country league membership".into())};refs.push(indices);}
  let domestic=self.members(self.field(player_country,"teams")?)?;let mut wanted=BTreeMap::new();let mut country_meta=BTreeMap::new();let mut home_power=String::new();
  // Country identities are selected before reading any rosters. Foreign clubs
  // remain bounded by the requested shortlist, even in a fifty-thousand-player save.
  for (_,cont) in self.members(self.field(world,"continent")?)?{for (_,foreign) in self.members(self.field(cont,"country")?)?{
   let name=self.text(self.field(foreign,"country")?)?;let country=if name==request.owner_country{player_country}else{foreign};
   if name==request.owner_country{home_power=self.text(self.field(cont,"power")?)?;}
   if request.selectors.iter().any(|x|x.country==name){
    for (index,(_,club)) in self.members(self.field(country,"teams")?)?.into_iter().enumerate(){let id=self.num(club,"id")? as u32;if request.selectors.iter().any(|x|x.country==name&&x.club_id==id){wanted.insert(self.economy_club_key(club)?,club);country_meta.insert(self.economy_club_key(club)?,(country,cont,index));}}
   }
  }}
  if !["strong","average","weak"].contains(&home_power.as_str()){return Err("Unsupported domestic transfer power group".into())}
  let owner_key=self.economy_club_key(owner)?;wanted.insert(owner_key.clone(),owner);
  if request.sales{for (_,club) in &domestic{wanted.insert(self.economy_club_key(*club)?,*club);}}
  let mut clubs=vec![];let mut indices=BTreeMap::new();let mut selected=vec![];let mut native_players=BTreeMap::new();
  let nation_module=modules.iter().find(|(k,_)|k.ends_with("def\\region\\nation_skill.script")).and_then(|(_,m)|self.globals(*m).ok());
  let nations=nation_module.as_ref().and_then(|g|g.get("nation_skill_def")).and_then(|n|self.object(*n).ok()).unwrap_or_default();
  for (club_key,node) in wanted{
   let country=self.text(self.field(node,"country")?)?;let id=self.num(node,"id")? as u32;let mut players=vec![];
   for (_,p) in self.members(self.field(node,"list")?)?{let fields=self.economy_player(p,&mut budget)?;let name=fields.required("name")?.text().ok_or("Missing transfer player name")?;let pk=self.economy_man_key(p)?;native_players.insert(pk.clone(),p);
    for target in &request.selectors{if target.country==country&&target.club_id==id&&target.name==name&&target.birthday.is_none_or(|b|fields.member("birthday").and_then(|v|v.number().ok())==Some(b)){selected.push((target.player_id,club_key.clone(),pk.clone()));}}
    players.push(fields);
   }
   let native_index=domestic.iter().position(|(_,n)|self.economy_club_key(*n).ok().as_ref()==Some(&club_key));let league=native_index.and_then(|i|refs.iter().position(|r: &Vec<usize>|r.contains(&i))).unwrap_or(usize::MAX);
   let (universal,intercept)=if let Some(n)=nations.get(&country){let f=self.object(*n)?;(f.contains_key("universal"),f.get("skill").is_some_and(|n|self.text(*n).ok().as_deref()==Some("skill_intercept")))}else{(false,false)};
   indices.insert(club_key.clone(),clubs.len());clubs.push(Club{key:club_key,name:self.text(self.field(node,"name")?)?,fields:self.economy_fields(node,&["id","country","gold","transfer_gold","config_easy_trade","trophy","national_power"],&mut budget)?,players,league,universal,intercept});
  }
  for target in &request.selectors{if selected.iter().filter(|(id,_,_)|*id==target.player_id).count()!=1{return Err(format!("Could not uniquely match {} in the running campaign. Reload the matching save and retry",target.name))}}
  let mut levels=vec![];for list in refs{let mut v=vec![];for i in list{let node=domestic.get(i).ok_or("Invalid native league club index")?.1;if let Some(&index)=indices.get(&self.economy_club_key(node)?){v.push(index)}}levels.push(v);}
  let calendar=self.field(campaign,"calendar")?;let date_node=self.field(calendar,"world")?;let year=self.num(date_node,"year")? as i32;let month=self.num(date_node,"month")? as i32;let day=self.num(date_node,"day")? as i32;
  let mut transfer_end=None;let mut window=None;for (_,e) in self.members(self.field(association,"events")?)?{let date=self.field(e,"date")?;let d=(self.num(date,"year")? as i32,self.num(date,"month")? as i32,self.num(date,"day")? as i32);if d<=(year,month,day){continue}let event=self.text(self.field(e,"event")?)?;if event=="transferEnd"&&transfer_end.is_none(){transfer_end=Some([d.0,d.1]);}if window.is_none(){if event=="transferEnd"{window=Some(true)}else if event=="circleStart"{window=Some(false)}}}
  let transfer=self.field(campaign,"transfer_data").ok().filter(|n|self.u32(*n+16).ok().is_some_and(|k|[16,32].contains(&k)));let mut picks=vec![];let mut boosted=BTreeSet::new();let mut incoming=Value::Null;let mut listed=BTreeSet::new();
  if let Some(data)=transfer{
   let map=self.object(data)?;
   for group in ["normal","extended"]{if let Some(&g)=map.get(group){if let Ok(list)=self.field(g,"list"){for (_,item) in self.members(list)?{if let Ok(man)=self.field(item,"man"){listed.insert(self.economy_man_key(man)?);}}}}}
   if let Some(&conts)=map.get("continent"){for (_,c) in self.members(conts)?{if let Ok(groups)=self.field(c,"sim").and_then(|n|self.field(n,"group")){for (_,g) in self.members(groups)?{if let Ok(list)=self.field(g,"list"){for (_,item) in self.members(list)?{if let Ok(man)=self.field(item,"man"){listed.insert(self.economy_man_key(man)?);}}}}}}}
   if let Some(&list)=map.get("pick"){for (_,p) in self.members(list)?{let mut value=self.economy_fields(p,&["r_request","r_gold","r_fame","r_fame2","negotiate","negotiate_paid"],&mut budget)?;value.put("man",Value::Text(self.economy_man_key(self.field(p,"man")?)?))?;picks.push(value);}}
   if let Some(&list)=map.get("value_boost"){for (_,p) in self.members(list)?{boosted.insert(self.economy_man_key(p)?);}}
   if let Some(&offer)=map.get("offer"){if [16,32].contains(&self.u32(offer+16)?){incoming=Value::Object(vec![("club".into(),Value::Text(self.economy_club_key(self.field(offer,"club")?)?)),("man".into(),self.economy_player(self.field(offer,"man")?,&mut budget)?)]);}}
  }else if let Ok(list)=self.field(campaign,"price_data"){for (_,p) in self.members(list)?{let mut value=self.economy_fields(p,&["r_request","r_gold","r_fame","r_fame2","negotiate","negotiate_paid"],&mut budget)?;value.put("man",Value::Text(self.economy_man_key(self.field(p,"man")?)?))?;picks.push(value);}}
  let season=self.num(calendar,"season")? as f32;let mut negotiation=BTreeSet::new();
  for (_,ck,pk) in &selected{let club=&clubs[*indices.get(ck).ok_or("Missing selected club")?];let p=club.players.iter().find(|p|p.member("key").and_then(Value::text)==Some(pk)).ok_or("Missing selected player")?;
   if ck==&owner_key{continue}if listed.contains(pk){return Err(format!("{} is already on a transfer list. Use its market quote; a direct enquiry follows different availability rules",p.required("name")?.text().unwrap_or("Player")))}
   let former=self.object(player)?.get("former_team").copied().map(|n|self.number(n)).transpose()?;let paid=picks.iter().find(|v|v.member("man").and_then(Value::text)==Some(pk)).and_then(|v|v.member("negotiate_paid")).and_then(|v|v.number().ok()).unwrap_or(0.)!=0.;
   if paid||former==Some(club.fields.required("id")?.number()? as f64){continue}
   let mut need=p.required("class")?.number()?==0.&&club.players.iter().filter(|p|p.member("class").and_then(|v|v.number().ok())==Some(0.)).count()==1;
   if season==0.{let mut ages:Vec<_>=club.players.iter().collect();ages.sort_by(|a,b|b.member("age").unwrap().number().unwrap().total_cmp(&a.member("age").unwrap().number().unwrap()));need|=ages.iter().take(6).any(|p|p.member("key").and_then(Value::text)==Some(pk));}else{need|=p.member("career").is_none();}
   if !need{if let Some(&(country,continent,_))=country_meta.get(ck){let chart=if club.fields.required("country")?.text()==Some(request.owner_country.as_str()){self.field(continent,"stat_chart")}else{self.field(country,"stat_chart")};if let Ok(chart)=chart{for (_,table) in self.members(chart)?{for (_,list) in self.members(table)?{for (_,row) in self.members(list)?{if self.field(row,"man").and_then(|v|self.economy_man_key(v)).ok().as_ref()==Some(pk)&&self.num(row,"pos").unwrap_or(99.)<=5.{need=true;}}}}}}}
   if need{negotiation.insert(pk.clone());}
  }
  let money_node=self.object(player)?.get("gold").copied().ok_or("Player money unavailable")?;let money=crate::transfer_forecast::currency(&self.roster_value(money_node,0,&mut budget)?)?;
  let glory_node=self.object(player)?.get("reputation").copied().ok_or("Player Glory unavailable")?;let glory=crate::transfer_forecast::currency(&self.roster_value(glory_node,0,&mut budget)?)?;
  let config=self.economy_fields(config,&["action_duration","easy_start","difficult_start"],&mut budget)?;
  Ok(Snapshot{generator:self.global_generator()?,date:format!("{year:04}-{month:02}-{day:02}"),owner:owner_key,config,player:Value::Null,clubs,levels,league_ids,power:home_power,pos_group:self.num(player_country,"pos_group")? as usize,selected,picks,incoming,transfer_end:transfer_end.ok_or("Next transfer end is unavailable")?,year,month,window:window.ok_or("Transfer-window status unavailable")?,season,negotiation,boosted,money,glory})
 }
}
/// This capture is independent of match lifecycle and the Squad > Opponent view.
pub fn read_transfer_forecast(request:&crate::transfer_forecast::Request)->Result<crate::transfer_forecast::Snapshot>{
 with_reader(|r,_|{let before=r.global_generator()?;let first=r.economy_snapshot(request)?;let capture=r.economy_snapshot(request)?;if before!=r.global_generator()?{return Err("The game advanced while reading offers. Leave it idle and retry".into())}if serde_json::to_vec(&first).map_err(|e|e.to_string())?!=serde_json::to_vec(&capture).map_err(|e|e.to_string())?{return Err("The club or offer inputs changed while reading. Leave the game idle and retry".into())}Ok(capture)})
}
