//! field_team.find_best_player_team/match. Ranking uses the action generator,
//! includes changed players and preserves native f32 arithmetic and scan order.
use crate::{draw_forecast::Generator,format::Result,roster::Capture};

#[derive(Debug,Clone,serde::Serialize)]
pub struct RankedPlayer {pub manage_id:u32,pub key:f32}
#[derive(Debug,serde::Serialize)]
pub struct RankedMatch {
    /// Physical side order, independent of the original kickoff side.
    pub teams:[Vec<RankedPlayer>;2],
    pub best_side:u8,
    pub best_manage_id:u32,
    pub generator:Generator,
}

fn team(roster:&Capture,generator:&mut Generator)->Result<Vec<RankedPlayer>> {
    let mut result=vec![];
    let mut raw=vec![];
    for man in roster.active.iter().chain(&roster.changed) {
        if !man.success_count.is_finite() || !man.energy.is_finite() {
            return Err("Invalid native player-performance inputs".into());
        }
        let success=man.success_count+crate::match_rewards::card_penalty(man.card)?;
        let key=-((success*1024.-man.energy)+generator.float(1.,&mut raw));
        result.push(RankedPlayer {manage_id:man.manage_id,key});
    }
    // Native sort(list,key) is stable; equal floating keys retain cohort order.
    result.sort_by(|a,b|a.key.total_cmp(&b.key));
    if result.is_empty() {return Err("Cannot rank an empty native team".into());}
    Ok(result)
}

/// `sides[physical_side]` identifies the original kickoff club. Native ranks
/// setup_team0 before setup_team1 even after the halftime physical-side swap.
/// The input generator is never advanced; the returned copy owns all draws.
pub fn rank(rosters:[&Capture;2],generator:&Generator,sides:[u8;2])->Result<RankedMatch> {
    if !matches!(sides,[0,1]|[1,0]) {return Err("Invalid native performance side map".into());}
    generator.validate()?;
    let mut generator=generator.clone();
    let first=if sides[0]==0 {0} else {1};
    let second=1-first;
    let a=team(rosters[first],&mut generator)?;
    let b=team(rosters[second],&mut generator)?;
    let best=if rosters[first].score>rosters[second].score {first}
        else if rosters[first].score<rosters[second].score {second}
        else if -b[0].key>=-a[0].key {second} else {first};
    let teams=if first==0 {[a,b]} else {[b,a]};
    let best_manage_id=teams[best][0].manage_id;
    Ok(RankedMatch {teams,best_side:best as u8,best_manage_id,generator})
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{native_ai_forecast::{self,tests::Input},native_ai_runtime::{Operation,Resets}};

    pub(crate) fn recorded_end()->(native_ai_forecast::Forecast,Input) {
        let mut input:Input=serde_json::from_str(include_str!(
            "../../tests/fixtures/native-continuous-minute86-after.json")).unwrap();
        let observed:Input=serde_json::from_str(include_str!(
            "../../tests/fixtures/native-continuous-fulltime-after.json")).unwrap();
        let (scene,draws,context,step)=crate::native_ai_adapter::replay(&input.scene,
            &input.draw_snapshot,&input.contact_context,1,&Operation::EndTurn).unwrap();
        step.native_logic.apply(&mut input.native_ai_snapshot);
        Resets {state:true,memory:false}.apply(&mut input.native_ai_snapshot);
        let played=native_ai_forecast::forecast(&scene,&draws,&context,&input.native_ai_snapshot,0).unwrap();
        (played,observed)
    }
    #[test]
    fn recorded_fulltime_ranking_includes_substituted_scorer_and_matches_native_rng() {
        let (played,observed)=recorded_end();
        assert_eq!(played.stop,"Period ended");
        let rosters=std::array::from_fn(|i|played.contact_context.restarts[i].roster.as_ref().unwrap());
        let before=serde_json::to_value(&played.draw_snapshot.generator).unwrap();
        let result=rank(rosters,&played.draw_snapshot.generator,[1,0]).unwrap();
        assert_eq!(before,serde_json::to_value(&played.draw_snapshot.generator).unwrap(),"ranking must be isolated");
        assert_eq!(serde_json::to_value(result.generator).unwrap(),
            serde_json::to_value(observed.draw_snapshot.generator).unwrap(),"all native action MT words and cursor");
        let winners:Vec<_>=observed.contact_context.restarts.iter().enumerate().flat_map(|(side,r)| {
            r.roster.as_ref().unwrap().statistics.as_ref().unwrap().players.iter().enumerate()
                .filter(|(_,p)|p.member("best").is_some_and(|v|v.truthy()))
                .map(move |(id,_)|(side as u8,id as u32))
        }).collect();
        assert_eq!(winners,vec![(result.best_side,result.best_manage_id)]);
        assert!(rosters[result.best_side as usize].changed.iter().any(|p|p.manage_id==result.best_manage_id),
            "the observed MVP was substituted out; field-slot IDs must not select his replacement");
        assert_eq!(serde_json::to_value(played.native_ai_snapshot).unwrap(),
            serde_json::to_value(observed.native_ai_snapshot).unwrap(),"no further AI draws at finalization");
    }
}
