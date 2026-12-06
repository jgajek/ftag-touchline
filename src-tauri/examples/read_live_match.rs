fn main() {
    if std::env::args().any(|a| a == "--terminal-only") {
        match ftag_editor::live_match::read_terminal_for_parity() {
            Ok(snapshot) => println!("{}", serde_json::to_string_pretty(&snapshot).unwrap()),
            Err(e) => { eprintln!("{e}"); std::process::exit(1); }
        }
        return;
    }
    let capture = if std::env::args().any(|a| a == "--include-ended") {
        ftag_editor::live_match::read_for_parity()
    } else { ftag_editor::live_match::read() };
    match capture {
        Ok(snapshot) => println!("{}", serde_json::to_string_pretty(&snapshot).unwrap()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
