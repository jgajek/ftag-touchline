use ftag_editor::{
    editor::Session,
    format::{Save, Value},
};
fn dump(s: &Save, id: u32, depth: usize) -> serde_json::Value {
    if let Ok(n) = s.number(id) {
        return serde_json::json!(n);
    }
    if let Ok(t) = s.string(id) {
        return serde_json::json!(t);
    }
    if let Ok(v) = s.vector(id) {
        return serde_json::json!(v);
    }
    if let Ok(Value::Map(ids, keys)) = s.value(id) {
        if depth == 0 {
            return serde_json::json!({"keys":keys,"count":ids.len()});
        }
        return serde_json::Value::Object(
            ids.iter()
                .zip(keys.iter())
                .enumerate()
                .map(|(i, (v, k))| {
                    (
                        if k.is_empty() {
                            i.to_string()
                        } else {
                            k.clone()
                        },
                        dump(s, *v, depth - 1),
                    )
                })
                .collect(),
        );
    }
    serde_json::json!(format!("{:?}", s.value(id)))
}
fn main() {
    let session = Session::open(std::env::args().nth(1).unwrap().into()).unwrap();
    println!("MANAGER {}", dump(&session.save, session.manager, 3));
    println!("TEAM {}", dump(&session.save, session.team, 1));
    for (parent, key) in [(session.team, "trainers"), (session.manager, "fans")] {
        if let Ok(id) = session.save.field(parent, key) {
            println!("{key} {}", dump(&session.save, id, 4));
        }
    }
    for p in session.roster.iter().take(3) {
        println!("PLAYER {}", dump(&session.save, *p, 2));
    }
}
