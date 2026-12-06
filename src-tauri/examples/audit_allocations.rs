use ftag_editor::{editor::Session, format::Value};
use std::{collections::BTreeMap, fs, path::PathBuf};
fn main() -> Result<(), String> {
    for dir in std::env::args().skip(1) {
        for f in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let path = f.path();
            let name = path.file_name().unwrap().to_string_lossy();
            if !name
                .rsplit('_')
                .next()
                .unwrap_or("")
                .chars()
                .all(|c| c.is_ascii_digit())
                || name.contains('.')
            {
                continue;
            }
            let s = Session::open(PathBuf::from(&path))?;
            let snap = s.snapshot()?;
            let mut offsets = BTreeMap::new();
            for p in snap.players {
                let sum: f32 = p.attributes.iter().sum();
                *offsets
                    .entry((sum - (20. + 3. * (p.level - 1.))) as i32)
                    .or_insert(0) += 1;
                if let Ok(id) = s.save.field(p.id, "class2") {
                    println!("secondary {name} {} {:?}", p.name, s.save.value(id)?);
                    if let Value::Map(ids, _) = s.save.value(id)? {
                        println!(
                            "secondary strings {:?}",
                            ids.iter().map(|&id| s.save.string(id)).collect::<Vec<_>>()
                        );
                    }
                }
            }
            println!("{name}: offsets {offsets:?}");
        }
    }
    Ok(())
}
