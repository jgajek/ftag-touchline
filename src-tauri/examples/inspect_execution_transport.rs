//! Read-only transport diagnostics for a retained native capture on stdin.
use std::io::{self, Read};
use sha2::{Digest, Sha256};
fn canonical(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Number(n) if n.as_f64() == Some(0.) => *n = 0.into(),
        serde_json::Value::Array(a) => a.iter_mut().for_each(canonical),
        serde_json::Value::Object(o) => o.values_mut().for_each(canonical),
        _ => {}
    }
}
fn main() -> Result<(), String> {
    let mut text=String::new(); io::stdin().read_to_string(&mut text).map_err(|e|e.to_string())?;
    let input:serde_json::Value=serde_json::from_str(&text).map_err(|e|e.to_string())?;
    #[derive(serde::Deserialize)]
    struct Direct { contact_context: ftag_editor::discipline::Captured }
    let direct:Direct=serde_json::from_str(&text).map_err(|e|e.to_string())?;
    let context:ftag_editor::discipline::Captured=serde_json::from_value(input["contact_context"].clone()).map_err(|e|e.to_string())?;
    let packet:ftag_editor::match_execution::Snapshot=serde_json::from_value(input["execution_snapshot"].clone()).map_err(|e|e.to_string())?;
    let mut raw=input["contact_context"].clone(); canonical(&mut raw);
    let mut typed=serde_json::to_value(&context).map_err(|e|e.to_string())?; canonical(&mut typed);
    let mut direct=serde_json::to_value(&direct.contact_context).map_err(|e|e.to_string())?; canonical(&mut direct);
    let hash=|v:&serde_json::Value|format!("{:x}",Sha256::digest(serde_json::to_vec(v).unwrap()));
    println!("{}",serde_json::json!({"expected":input["execution_snapshot"]["public_binding"],
        "raw_hash":hash(&raw),"typed_hash":hash(&typed),"direct_hash":hash(&direct),"raw":raw,"typed":typed,"direct":direct,
        "restore_error":packet.restore(&context).err()}));
    Ok(())
}
