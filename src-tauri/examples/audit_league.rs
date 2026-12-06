use ftag_editor::editor::Session;
fn main() {
    let s = Session::open(std::env::args().nth(1).unwrap().into()).unwrap();
    println!(
        "{}",
        serde_json::to_string_pretty(&s.domestic_league().unwrap()).unwrap()
    );
}
