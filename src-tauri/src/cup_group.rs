//! Manager-relevant projection of cupTours.make_group_result/merge_group_stat.
//! Pair indices refer to cup_table.teams, not campaign club IDs. Membership is
//! reconstructed from the ordered first two rounds, never from a results graph.
use crate::{format::Result,manager_motivation::CupGroup};
use serde::{Deserialize,Serialize};

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {pub teams:[u32;2],pub score:Option<[f32;2]>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub team_count:u32,
    /// Resolved native precedence: cup.group_size, association.setup.group_teams,
    /// then four. This is not inferred from the number of scheduled matches.
    pub group_size:u32,
    /// The current round's numeric `group` member, not its textual tour suffix.
    pub current_round:usize,
    /// group0, group1, ... in numeric order. Native text + number replaces #
    /// with decimal digits, so `group#` + 0 looks up `group0`.
    pub rounds:Vec<Vec<Game>>,
}
#[derive(Clone,Copy,Default)]
struct Stat {played:f32,points:f32}

impl Schedule {
    /// Return points in the original fixture home/away order. Native manager
    /// logic takes the HOME club's played count even when the human is away.
    /// All completed results through current_round inclusive count; dates and
    /// score1/penalty results have no role in this native group branch.
    pub fn progress(&self,fixture:[u32;2])->Result<CupGroup> {
        let n=self.group_size as usize;
        if !(2..=64).contains(&n) || self.team_count==0 || self.team_count>4096
            || fixture[0]==fixture[1] || fixture.iter().any(|id|*id>=self.team_count)
            || self.rounds.len()>128 || self.current_round>=self.rounds.len()
            || n%2==1 && self.rounds.len()<2 {
            return Err("Incomplete or invalid native cup group schedule".into());
        }
        let pair_count=n/2;
        let initial=&self.rounds[0];
        if initial.is_empty() || initial.len()%pair_count!=0 || initial.len()>4096 {
            return Err("Native group0 does not partition into complete groups".into());
        }
        if n%2==1 && self.rounds[1].len()!=initial.len() {
            return Err("Odd native groups need the matching group1 membership rows".into());
        }
        // Validate all supplied indices before indexing. Unsupported damaged
        // schedules stay unknown instead of manufacturing a points table.
        for round in &self.rounds {
            if round.len()!=initial.len() {return Err("Inconsistent native cup group round size".into());}
            for game in round {
                if game.teams[0]==game.teams[1] || game.teams.iter().any(|id|*id>=self.team_count)
                    || game.score.is_some_and(|s|s.iter().any(|v|!v.is_finite() || *v<0. || v.fract()!=0. || *v>1_000_000.)) {
                    return Err("Invalid native cup group pair or result".into());
                }
            }
        }
        let mut groups=Vec::new();let mut assigned=vec![false;self.team_count as usize];
        for (i,chunk) in initial.chunks_exact(pair_count).enumerate() {
            let mut members=chunk.iter().flat_map(|g|g.teams).collect::<Vec<_>>();
            if n%2==1 {
                for game in &self.rounds[1][i*pair_count..(i+1)*pair_count] {
                    for id in game.teams {if !members.contains(&id) {members.push(id);}}
                }
            }
            if members.len()!=n {return Err("Incomplete native cup group membership".into());}
            for id in &members {
                if std::mem::replace(&mut assigned[*id as usize],true) {
                    return Err("Ambiguous native cup group membership".into());
                }
            }
            groups.push(members);
        }
        let Some(group)=groups.iter().find(|g|fixture.iter().all(|id|g.contains(id))) else {
            return Ok(CupGroup::NoMatchingGroup);
        };
        let mut stats=vec![Stat::default();self.team_count as usize];
        for game in self.rounds[..=self.current_round].iter().flatten() {
            if let Some(score)=game.score {
                let [a,b]=game.teams.map(|id|id as usize);
                stats[a].played+=1.;stats[b].played+=1.;
                if score[0]>score[1] {stats[a].points+=3.;}
                else if score[0]<score[1] {stats[b].points+=3.;}
                else {stats[a].points+=1.;stats[b].points+=1.;}
            }
        }
        let [a,b]=fixture.map(|id|stats[id as usize]);
        if a.played>(n as f32-1.)*2. || b.played>(n as f32-1.)*2. {
            return Err("Native cup group has more results than its match count".into());
        }
        Ok(CupGroup::Matching{teams:group.len() as u32,played:a.played,points:[a.points,b.points]})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(a:u32,b:u32,score:Option<[f32;2]>)->Game {Game{teams:[a,b],score}}
    fn schedule()->Schedule {Schedule{team_count:8,group_size:4,current_round:1,rounds:vec![
        vec![game(0,1,Some([2.,0.])),game(2,3,None),game(4,5,Some([0.,0.])),game(6,7,None)],
        vec![game(0,2,None),game(1,3,Some([1.,1.])),game(4,6,None),game(5,7,None)],
        vec![game(0,3,Some([9.,0.])),game(1,2,None),game(4,7,None),game(5,6,None)]]}}
    fn check(s:&Schedule,pair:[u32;2],played:f32,points:[f32;2],teams:u32) {
        match s.progress(pair).unwrap() {
            CupGroup::Matching{teams:t,played:n,points:p}=>{assert_eq!(t,teams);assert_eq!(n,played);assert_eq!(p,points);},
            _=>panic!("Missing group"),
        }
    }
    #[test]
    fn includes_current_completed_rows_excludes_future_and_uses_original_home_count() {
        let s=schedule();check(&s,[0,1],1.,[3.,1.],4);check(&s,[1,0],2.,[1.,3.],4);
        assert!(matches!(s.progress([0,4]).unwrap(),CupGroup::NoMatchingGroup));
    }
    #[test]
    fn early_unplayed_matches_do_not_split_the_group_into_pair_components() {
        let mut s=schedule();s.current_round=0;
        for r in &mut s.rounds {for g in r {g.score=None;}}
        check(&s,[0,3],0.,[0.,0.],4);
    }
    #[test]
    fn odd_groups_use_group1_to_recover_the_club_with_a_first_round_bye() {
        let three=Schedule{team_count:6,group_size:3,current_round:0,rounds:vec![
            vec![game(0,1,Some([1.,1.])),game(3,4,None)],
            vec![game(1,2,Some([2.,0.])),game(4,5,None)]]};
        check(&three,[0,2],1.,[1.,0.],3);
        let five=Schedule{team_count:5,group_size:5,current_round:1,rounds:vec![
            vec![game(0,1,None),game(2,3,None)],vec![game(0,2,None),game(1,4,Some([0.,1.]))]]};
        check(&five,[4,3],1.,[3.,0.],5);
    }
    #[test]
    fn incomplete_ambiguous_and_nonfinite_captures_are_rejected() {
        let mut s=schedule();s.current_round=3;assert!(s.progress([0,1]).is_err());
        s=schedule();s.rounds[0][1].teams=[0,3];assert!(s.progress([0,1]).is_err());
        s=schedule();s.rounds[1].pop();assert!(s.progress([0,1]).is_err());
        s=schedule();s.rounds[0][0].score=Some([f32::NAN,0.]);assert!(s.progress([0,1]).is_err());
        s=schedule();s.rounds[0][0].teams=[0,99];assert!(s.progress([0,1]).is_err());
        s=schedule();s.group_size=3;s.rounds.truncate(1);assert!(s.progress([0,1]).is_err());
    }
}
