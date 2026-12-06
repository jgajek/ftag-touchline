//! Read-only controller verification. This does not enable cup simulations.
use std::io::{self, BufRead, Write};
use ftag_editor::{draw_forecast::Generator, shootout::{Series, Participant, Outcome}};
use serde::Deserialize;
#[derive(Deserialize)]
struct Request { teams: [Vec<Participant>; 2], regular_score: [u32; 2], seed: u32, outcomes: Vec<Outcome> }
fn main() {
    let mut out = io::stdout();
    for line in io::stdin().lock().lines() {
        let result: Result<serde_json::Value, String> = (|| {
            let r: Request = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let mut generator = Generator::from_native_seed(r.seed);
            let mut raw = vec![];
            let mut s = Series::start(&r.teams, r.regular_score, &mut generator, &mut raw)?;
            let mut history = vec![];
            for outcome in r.outcomes {
                history.push(serde_json::json!({"kick": s.record(outcome)?, "outcome": outcome, "score": s.score(), "winner": s.winner(), "next": s.next()}));
            }
            Ok(serde_json::json!({"series": s, "history": history, "next": s.next(), "winner": s.winner(), "raw": raw, "generator": generator}))
        })();
        writeln!(out, "{}", serde_json::to_string(&result).unwrap()).unwrap();
        out.flush().unwrap();
    }
}
