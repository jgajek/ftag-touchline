//! Transport the execution helpers that Captured deliberately omits from JSON.
//! This packet supplies neither fixture facts nor a whole-match starting ledger.
use crate::{discipline::Captured,format::Result,roster::Value};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
fn digest<T:Serialize>(value:&T)->Result<String> {
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(value).map_err(|e|e.to_string())?)))
}
/// Borrow retained values: cache keys do not clone whole player runtime trees.
pub(crate) fn private_fields(c:&Captured)->Vec<(u32,&Option<Value>,bool)> {
    c.players.iter().map(|(&id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect()
}
pub fn fingerprint(c:&Captured)->Result<String> {digest(&(c,private_fields(c)))}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Player {id:u32,ability:Option<Value>,pressing_known:bool}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {version:u8,public_binding:String,players_json:String,negative_zero_paths:Vec<String>,binding:String}
/// JavaScript JSON turns -0 into 0. Bind numeric zeros canonically and retain
/// their original signs separately; private runtime values travel as a string.
fn canonical(value:&mut serde_json::Value,path:&str,negative:&mut Vec<String>) {
    match value {
        serde_json::Value::Number(n) if n.as_f64()==Some(0.)=>{
            if n.as_f64().unwrap().is_sign_negative() {negative.push(path.into());}
            *n=serde_json::Number::from(0);
        },
        serde_json::Value::Array(items)=>for (i,item) in items.iter_mut().enumerate() {canonical(item,&format!("{path}/{i}"),negative);},
        serde_json::Value::Object(items)=>for (key,item) in items {canonical(item,&format!("{path}/{}",key.replace('~',"~0").replace('/',"~1")),negative);},
        _=>{},
    }
}
/// Check retained inputs for an in-memory native continuation without
/// allocating a public transport packet. Keep the exact same readiness guard
/// as `from_native_capture`; packet creation and binding remain separate.
pub(crate) fn validate_native_capture(context: &Captured) -> Result<()> {
    if context.restarts.iter().any(|r| r.pressing.is_none())
        || context.players.values().any(|p| !p.pressing_cache_known)
    {
        return Err("Native execution capture requires both pressing lists".into());
    }
    // Follow calls this for each observation. Inspect the same first usable
    // refresh source without copying both squads or constructing ability trees.
    let mut refreshed=std::collections::BTreeSet::new();
    for restart in &context.restarts {
        let Some(roster)=&restart.roster else {continue;};
        for man in &roster.active {
            let Some(runtime)=&man.runtime else {continue;};
            let Some(player)=context.players.get(&man.field_id) else {continue;};
            if player.ability_state.is_none() && refreshed.insert(man.field_id) {
                for key in crate::discipline::ABILITY_REFRESH_FIELDS {
                    runtime.values.required(key)?;
                }
            }
        }
    }
    if context.players.iter().any(|(id,p)| p.ability_state.is_none() && !refreshed.contains(id)) {
        return Err("Native execution capture is missing retained ability inputs".into());
    }
    Ok(())
}
impl Snapshot {
    pub fn capture(context:&Captured)->Result<Self> {
        let players:Vec<_>=context.players.iter().map(|(&id,p)|Player{id,ability:p.ability_state.clone(),pressing_known:p.pressing_cache_known}).collect();
        let mut public=serde_json::to_value(context).map_err(|e|e.to_string())?;let mut negative_zero_paths=vec![];
        canonical(&mut public,"",&mut negative_zero_paths);
        let mut out=Self{version:1,public_binding:digest(&public)?,players_json:serde_json::to_string(&players).map_err(|e|e.to_string())?,negative_zero_paths,binding:String::new()};
        out.binding=out.content_binding()?;Ok(out)
    }
    /// Native capture has already read and synchronized both pressing lists.
    /// Check that future ability refresh has all its actual retained inputs;
    /// do not eagerly refresh abilities or infer any learned rank here.
    pub fn from_native_capture(context:&Captured)->Result<Self> {
        validate_native_capture(context)?;
        Self::capture(context)
    }
    fn content_binding(&self)->Result<String> {digest(&(self.version,&self.public_binding,&self.players_json,&self.negative_zero_paths))}
    pub fn restore(&self,public:&Captured)->Result<Captured> {
        let mut value=serde_json::to_value(public).map_err(|e|e.to_string())?;canonical(&mut value,"",&mut vec![]);
        let players:Vec<Player>=serde_json::from_str(&self.players_json).map_err(|e|e.to_string())?;
        if self.version!=1 || self.binding!=self.content_binding()? || self.public_binding!=digest(&value)?
            || players.len()!=public.players.len()
            || players.iter().zip(&public.players).any(|(p,(&id,n))|p.id!=id || n.id!=id) {
            return Err("Execution packet is stale, changed, or belongs to another capture".into());
        }
        for path in &self.negative_zero_paths {
            let number=value.pointer_mut(path).ok_or("Invalid execution zero-sign path")?;
            if number.as_f64()!=Some(0.) {return Err("Invalid execution zero-sign value".into());}
            *number=serde_json::Value::Number(serde_json::Number::from_f64(-0.).unwrap());
        }
        let mut restored:Captured=serde_json::from_value(value).map_err(|e|e.to_string())?;
        for p in &players {
            let n=restored.players.get_mut(&p.id).unwrap();n.ability_state=p.ability.clone();n.pressing_cache_known=p.pressing_known;
        }
        Ok(restored)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_memory_readiness_matches_packet_errors_without_mutating_capture() {
        // Keep an independent reference to the former clone-and-refresh path.
        let original=|context:&Captured|->Result<()> {
            if context.restarts.iter().any(|r|r.pressing.is_none())
                || context.players.values().any(|p|!p.pressing_cache_known) {
                return Err("Native execution capture requires both pressing lists".into());
            }
            let mut check=context.clone();check.prepare_ability_refresh()?;
            if check.players.values().any(|p|p.ability_state.is_none()) {
                return Err("Native execution capture is missing retained ability inputs".into());
            }
            Ok(())
        };
        for source in [
            include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/specialist-kickoff.json"),
            include_str!("../../tests/fixtures/native-pending-substitution-before-pass.json"),
        ] {
            let state: crate::simulation::State = serde_json::from_str(source).unwrap();
            let mut base = state.contact_context;
            crate::pressing::synchronize(&mut base).unwrap();
            for player in base.players.values_mut() {
                player.ability_state = None;
            }
            assert!(validate_native_capture(&base).is_ok());
            for mode in 0..12 {
                let mut context = base.clone();
                let field = context.restarts[0].roster.as_ref().unwrap().active[0].field_id;
                match mode {
                    0 => (),
                    1 => context.restarts[0].pressing = None,
                    2 => {
                        context
                            .players
                            .get_mut(&field)
                            .unwrap()
                            .pressing_cache_known = false
                    }
                    3 => {
                        context.restarts[0].roster.as_mut().unwrap().active[0]
                            .runtime
                            .as_mut()
                            .unwrap()
                            .values = Value::Object(vec![]).into()
                    }
                    4 => context.restarts[0].roster.as_mut().unwrap().active[0].runtime = None,
                    5 => {
                        context.restarts[0].roster.as_mut().unwrap().active[0].runtime = None;
                        context.players.get_mut(&field).unwrap().ability_state =
                            Some(Value::Object(vec![]));
                    }
                    6 => context.game.duration = -0.,
                    7 => context.restarts[1].pressing = None,
                    8|9 => {
                        let roster=context.restarts[0].roster.as_mut().unwrap();
                        let mut duplicate=roster.active[0].clone();
                        duplicate.runtime.as_mut().unwrap().values=Value::Object(vec![]).into();
                        if mode==8 {roster.active.push(duplicate);} else {roster.active.insert(0,duplicate);}
                    }
                    10 => context.restarts[0].roster.as_mut().unwrap().active.clear(),
                    11 => {
                        context.players.get_mut(&field).unwrap().ability_state=Some(Value::Null);
                        context.restarts[0].roster.as_mut().unwrap().active[0].runtime=None;
                    }
                    _ => unreachable!(),
                }
                let before = fingerprint(&context).unwrap();
                let packet = Snapshot::from_native_capture(&context);
                let ready = validate_native_capture(&context);
                assert_eq!(ready,original(&context),"mode {mode}: original readiness contract");
                assert_eq!(packet.err(), ready.err(), "mode {mode}");
                assert_eq!(before, fingerprint(&context).unwrap());
            }
        }
    }
    #[test]
    fn private_execution_roundtrip_is_bound_to_the_exact_public_capture() {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut context=s.contact_context;context.prepare_ability_refresh().unwrap();crate::pressing::synchronize(&mut context).unwrap();
        context.game.duration=-0.;
        context.players.values_mut().next().unwrap().ability_state.as_mut().unwrap()
            .member_mut("base").unwrap().member_mut("param").unwrap().put("prec",Value::Number(-0.)).unwrap();
        let packet=Snapshot::capture(&context).unwrap();
        let mut raw=serde_json::to_value(&context).unwrap();canonical(&mut raw,"",&mut vec![]);
        let raw:Captured=serde_json::from_value(raw).unwrap();
        assert_ne!(fingerprint(&raw).unwrap(),fingerprint(&context).unwrap());
        let packet:Snapshot=serde_json::from_value(serde_json::to_value(&packet).unwrap()).unwrap();
        assert_eq!(fingerprint(&packet.restore(&raw).unwrap()).unwrap(),fingerprint(&context).unwrap());
        let mut changed=raw.clone();changed.campaign_generator.index+=1;assert!(packet.restore(&changed).is_err());
        let mut altered=packet.clone();altered.players_json.push(' ');assert!(altered.restore(&raw).is_err());
        assert!(Snapshot::from_native_capture(&raw).is_err());
        Snapshot::from_native_capture(&context).unwrap();
    }
}
