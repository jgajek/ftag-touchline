//! Confirm the duplicate-name regression fixture contains real combinations.
fn main()->Result<(),String> {
    let mut rows=vec![];
    for (name,raw) in [("continuous",include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")),
        ("away",include_str!("../../tests/fixtures/constructed-away-kickoff.json")),
        ("specialist",include_str!("../../tests/fixtures/specialist-kickoff.json"))] {
        let state:ftag_editor::simulation::State=serde_json::from_str(raw).map_err(|e|e.to_string())?;
        let state=ftag_editor::preparation_advice::human_perspective(&state)?;
        let assessment=ftag_editor::formation_matchup::assess(&state)?;
        rows.push(serde_json::json!({"fixture":name,"openings":assessment.attacking_openings}));
    }
    assert!(rows.iter().any(|r|!r["openings"].as_array().unwrap().is_empty()),"Require a real combination fixture");
    println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);
    Ok(())
}
