fn main() {
    for (source, key) in [
        ("soccer_country", "POL"),
        ("soccer_clubs", "POL:0"),
        ("soccer_squad", "1255"),
    ] {
        let r = ftag_editor::rosters::fetch(source, key, "").unwrap();
        println!(
            "{source}: {} HTML bytes",
            r["data"]["html"].as_str().unwrap().len()
        );
    }
}
