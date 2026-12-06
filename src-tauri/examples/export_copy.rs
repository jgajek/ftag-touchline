//! Optional CLI for inspecting saves and applying a reviewed Edits JSON document.
use ftag_editor::editor::{Edits, Session};
use std::{fs, path::PathBuf};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let path = PathBuf::from(
        args.get(1)
            .ok_or("Usage: export_copy SAVE [EDITS_JSON NEW_OUTPUT_PATH]")?,
    );
    let s = Session::open(path)?;
    if args.len() == 2 {
        println!(
            "{}",
            serde_json::to_string_pretty(&s.snapshot()?).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if args.len() != 4 {
        return Err("Provide edits JSON and a new output filename".into());
    }
    let e: Edits = serde_json::from_slice(&fs::read(&args[2]).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let result = s.write(&e, &PathBuf::from(&args[3]), false)?;
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    Ok(())
}
