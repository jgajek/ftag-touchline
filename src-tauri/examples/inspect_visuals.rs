use ftag_editor::{editor::Session, format::Value};
fn main() -> Result<(), String> {
    let s = Session::open(std::env::args().nth(1).ok_or("save")?.into())?;
    for (label, id) in [("team", s.team), ("player", s.roster[0])] {
        println!("{label} {id}");
        if let Value::Map(ids, keys) = s.save.value(id)? {
            for (k, v) in keys.iter().zip(ids.iter().copied()) {
                let val = s.save.value(v)?;
                println!(
                    "{k} {v} {:?}",
                    match val {
                        Value::Bytes(t, r) => format!(
                            "Bytes {t} len={} start={:?}",
                            r.len(),
                            &s.save.bytes[r.start..(r.start + 50).min(r.end)]
                        ),
                        _ => format!("{val:?}"),
                    }
                );
            }
        }
    }
    Ok(())
}
