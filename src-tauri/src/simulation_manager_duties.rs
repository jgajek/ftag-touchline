//! Offline hypotheses, not native managerial behavior or calibrated utility.
use crate::{discipline::Captured, formation::ScoreParameters, format::Result,
    roster::Value};

pub(crate) fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("FTAG_MANAGER_DUTY_MODE").as_deref() {
        Ok("role_gain") => 1,
        Ok("opponent_role_gain") => 2,
        Ok("incoming_quality") => 3,
        Ok("slot_quality") => 4,
        Ok("opponent_slot_quality") => 5,
        _ => 0,
    })
}

/// Manager drag/drop swaps campaign placements, retaining the incoming class.
/// Use that destination, not a transient live square or stale loaded start tile.
pub(crate) fn destination_role(roster:&crate::roster::Capture,outgoing:usize)->Result<usize> {
    let player=roster.players.get(outgoing).ok_or("Missing duty substitution destination")?;
    Ok(crate::formation_placement::position(player.placement()?,0.)?.role)
}

pub(crate) struct Candidate {
    pub choice: crate::substitution_decisions::Choice,
    pub gain: f32,
    pub quality: f32,
}
/// Preserve the incumbent outgoing identity. Native scores for unrelated roles
/// never compete here; sufficient energy relief was checked by the caller.
pub(crate) fn within_outgoing(reference: &crate::substitution_decisions::Choice,
    candidates: &[Candidate]) -> Option<crate::substitution_decisions::Choice>
{
    let mut best: Option<&Candidate> = None;
    for candidate in candidates.iter().filter(|c| c.choice.outgoing==reference.outgoing) {
        if best.is_none_or(|b| candidate.quality>b.quality ||
            candidate.quality==b.quality && candidate.gain>b.gain) {
            best=Some(candidate);
        }
    }
    best.map(|b| b.choice.clone())
}

/// Classify the loaded opponent's retained formation, never its staged campaign
/// replacement cohort. Native attack_type requires club-local starting tiles.
pub(crate) fn parameters(c: &Captured, team: u8, mut scores: ScoreParameters)
    -> Result<ScoreParameters>
{
    let side = 1-team as usize;
    let roster = c.restarts[side].roster.as_ref().ok_or("Missing duty opponent roster")?;
    let mut players = vec![];
    for active in &roster.active {
        let mut player = roster.players.get(active.manage_id as usize)
            .ok_or("Missing loaded duty opponent")?.clone();
        let [x,y] = active.start_position.ok_or("Missing duty opponent starting tile")?;
        let tile = if side==0 {[y as f32,x as f32]} else {[(6-y) as f32,(11-x) as f32]};
        player.put("placement", Value::Vector(tile.to_vec()))?;
        players.push(player);
    }
    let attack = crate::formation_analysis::attack_type(&players)?;
    if matches!(attack.defense_type.as_deref(),
        Some("flank_run_df" | "head_play_df" | "far_pass_flank_run_df")) {
        scores.bump_ld = attack.positions.flank[1]!=0.;
        scores.bump_rd = attack.positions.flank[5]!=0.;
    }
    scores.bump_head_play = attack.defense_type.as_deref()==Some("head_play_df");
    Ok(scores)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_role_matches_staged_substitution_even_with_different_loaded_tile() {
        let (_,mut c,_)=crate::simulation_manager::tests::fixture();
        let r=c.restarts[0].roster.as_mut().unwrap();
        let outgoing=r.active[1].manage_id as usize;
        r.players[outgoing].put("placement",Value::Vector(vec![3.,5.])).unwrap();
        r.players[outgoing].put("class",Value::Number(1.)).unwrap();
        r.active[1].start_position=Some([1,1]);
        let incoming=(0..r.players.len()).find(|&i|r.can_manual_substitute(outgoing,i).unwrap()).unwrap();
        let before=serde_json::to_vec(r).unwrap();
        assert_eq!(destination_role(r,outgoing).unwrap(),2);
        assert_eq!(r.players[outgoing].basic_class().unwrap(),1);
        assert_eq!(serde_json::to_vec(r).unwrap(),before);
        let selected_class=r.players[incoming].member("class2").cloned();
        let mut staged=r.clone();staged.stage_manual_substitution(outgoing,incoming).unwrap();
        assert_eq!(staged.players[incoming].placement().unwrap(),[3.,5.]);
        assert_eq!(staged.players[incoming].member("class2").cloned(),selected_class);
        r.players[outgoing].put("placement",Value::Vector(vec![0.,-1.])).unwrap();
        assert!(destination_role(r,outgoing).is_err());
    }
    #[test]
    fn incoming_quality_preserves_outgoing_identity_and_stable_ties() {
        let choice=|outgoing,incoming|crate::substitution_decisions::Choice{team:0,outgoing,incoming};
        let candidates=vec![
            Candidate{choice:choice(2,1),gain:33.,quality:0.855},
            Candidate{choice:choice(8,99),gain:90.,quality:100.},
            Candidate{choice:choice(2,24),gain:32.,quality:1.504},
            Candidate{choice:choice(2,25),gain:32.,quality:1.504},
        ];
        assert_eq!(within_outgoing(&choice(2,1),&candidates),Some(choice(2,24)));
        assert_eq!(within_outgoing(&choice(5,1),&candidates),None);
    }
    #[test]
    fn opponent_bonuses_use_loaded_starting_cohort_and_local_orientation() {
        let (_,mut c,_) = crate::simulation_manager::tests::fixture();
        for side in 0..2 {
            let r=c.restarts[side].roster.as_mut().unwrap();
            for p in &mut r.players { p.put("class_star",Value::Number(1.)).unwrap(); }
            let id=r.active[1].manage_id as usize;
            r.active[1].start_position=Some(if side==0 {[8,3]} else {[3,3]});
            r.players[id].put("class_star",Value::Number(2.)).unwrap();
            r.players[id].put("class",Value::Number(3.)).unwrap();
            r.players[id].put("class2",Value::Object(vec![("a".into(),Value::Text("cf".into()))])).unwrap();
            r.players[id].put("placement",Value::Vector(vec![0.,-1.])).unwrap();
            r.players[id].put("skill",Value::Object(vec![("".into(),Value::Object(vec![
                ("id".into(),Value::Text("skill_head_play".into())),("level".into(),Value::Number(2.))])),
                ("".into(),Value::Null)])).unwrap();
        }
        let before=serde_json::to_vec(&c).unwrap();
        for team in 0..2 {
            let p=parameters(&c,team,Default::default()).unwrap();
            assert!(p.bump_head_play);
            assert!(!p.bump_ld && !p.bump_rd);
        }
        assert_eq!(serde_json::to_vec(&c).unwrap(),before);
        c.restarts[1].roster.as_mut().unwrap().active[1].start_position=None;
        assert!(parameters(&c,0,Default::default()).is_err());
    }
}
