use ftag_editor::{
    editor::{Edits, Session},
    player_rules::{apply, RuleAction},
};
use serde::Deserialize;
use std::{
    io::{self, Read},
    path::PathBuf,
};
#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    edits: Edits,
    player: u32,
    action: Option<RuleAction>,
}
fn main() -> Result<(), String> {
    let path = PathBuf::from(std::env::args().nth(1).ok_or("Provide save path")?);
    let session = Session::open(path.clone())?;
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.trim().is_empty() {
        println!("{}", serde_json::to_string(&session.snapshot()?).unwrap());
        return Ok(());
    }
    let request: Request = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let (bytes, _) = session.edited(&request.edits)?;
    let current = Session::from_bytes(path, bytes)?;
    let result = if let Some(action) = request.action {
        apply(&current, request.player, &action)?
    } else {
        current
    };
    println!("{}", serde_json::to_string(&result.snapshot()?).unwrap());
    Ok(())
}
