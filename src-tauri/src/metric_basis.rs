//! Compact, immutable starting facts for exact whole-match metric accounting.
use super::{number,stat,side,counters,energy,PlayerMetrics,TeamMetrics};
use crate::{format::Result,roster::{Capture,Value},simulation::State};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
const STATS:[&str;5]=["pass","save","capture","card1","card2"];
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerBasis {stats:[f64;4],injury_days:f64}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct TeamBasis {identity:String,score:f32,energy:f64,stats:[f64;5],shots:f64,corners:f64,players:Vec<PlayerBasis>}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetricBasis {teams:[TeamBasis;2]}
fn identity(r:&Capture)->Result<String> {
    let mut club=vec![];
    for key in ["id","name","country"] {
        club.push((key,r.team_fields.iter().find(|(k,_)|k==key).map(|(_,v)|v).ok_or("Missing metric-basis club identity")?));
    }
    let players=r.players.iter().map(|p|{
        if p.member("name").and_then(Value::text).is_none() {return Err("Missing metric-basis player name".into());}
        Ok(["name","team","nation","look"].map(|key|p.member(key)))
    }).collect::<Result<Vec<_>>>()?;
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(&(club,players)).map_err(|e|e.to_string())?)))
}
impl MetricBasis {
    pub fn capture(initial:&State)->Result<Self> {
        if !matches!(initial.sides,[0,1]|[1,0]) {return Err("Invalid metric-basis sides".into());}
        let team=|club:usize|->Result<TeamBasis>{
            let physical=side(initial,club);let c=&initial.contact_context;
            let roster=c.restarts[physical].roster.as_ref().ok_or("Missing metric-basis roster")?;
            let players=roster.players.iter().enumerate().map(|(id,p)|{
                let stats=roster.statistics.as_ref().and_then(|s|s.players.get(id));
                PlayerBasis{stats:["goal","pass","save","capture"].map(|key|number(stats.and_then(|s|s.member(key)))),injury_days:number(p.member("trauma_recover"))}
            }).collect();
            Ok(TeamBasis{identity:identity(roster)?,score:roster.score,energy:energy(initial,club)?,
                stats:STATS.map(|key|stat(c,physical,key)),shots:counters(initial,club,"kick_count"),
                corners:counters(initial,club,"corner_count"),players})
        };
        let out=Self{teams:[team(0)?,team(1)?]};out.validate()?;Ok(out)
    }
    pub fn validate(&self)->Result<()> {
        for team in &self.teams {
            if team.identity.len()!=64 || team.players.is_empty() || team.players.len()>1024
                || !team.score.is_finite() || !team.energy.is_finite() || !team.shots.is_finite() || !team.corners.is_finite()
                || team.stats.iter().any(|n|!n.is_finite())
                || team.players.iter().any(|p|!p.injury_days.is_finite() || p.stats.iter().any(|n|!n.is_finite())) {
                return Err("Invalid starting metric basis".into());
            }
        }
        Ok(())
    }
    pub fn validate_rosters(&self,current:&State)->Result<()> {
        self.validate()?;
        if !matches!(current.sides,[0,1]|[1,0]) {return Err("Invalid current metric sides".into());}
        for club in 0..2 {
            let roster=current.contact_context.restarts[side(current,club)].roster.as_ref().ok_or("Missing current metric roster")?;
            if roster.players.len()!=self.teams[club].players.len() || identity(roster)?!=self.teams[club].identity {
                return Err("Starting metrics belong to different clubs or roster order".into());
            }
        }
        Ok(())
    }
    /// XP is deliberately supplied by the caller's match ledger, as in between().
    pub fn between(&self,end:&State)->Result<[TeamMetrics;2]> {
        self.validate_rosters(end)?;let score=crate::simulation::score(end);
        let mut out=[TeamMetrics::default(),TeamMetrics::default()];
        for club in 0..2 {
            let physical=side(end,club);let old=&self.teams[club];
            let new=end.contact_context.restarts[physical].roster.as_ref().unwrap();
            let mut players=vec![];
            for (id,player) in new.players.iter().enumerate() {
                let current=new.statistics.as_ref().and_then(|s|s.players.get(id));
                let gains:[f64;4]=std::array::from_fn(|i|number(current.and_then(|v|v.member(["goal","pass","save","capture"][i])))-old.players[id].stats[i]);
                players.push(PlayerMetrics{manage_id:id,name:player.required("name")?.text().unwrap_or("").into(),
                    goals:gains[0],assists:gains[1],saves:gains[2],tackles:gains[3]});
            }
            let injury_days=new.players.iter().enumerate().map(|(id,p)|(number(p.member("trauma_recover"))-old.players[id].injury_days).max(0.)).sum();
            let delta=|i|stat(&end.contact_context,physical,STATS[i])-old.stats[i];
            out[club]=TeamMetrics{loan_appearances:super::loan_appearances(end,club),development_xp:0.,goals_scored:(score[club]-old.score) as f64,
                goals_conceded:(score[1-club]-self.teams[1-club].score) as f64,
                assists:delta(0),saves:delta(1),tackles:delta(2),positional_xp:0.,yellow_cards:delta(3),red_cards:delta(4),
                added_injury_days:injury_days,energy_spent:old.energy-energy(end,club)?,
                shots:counters(end,club,"kick_count")-old.shots,
                opponent_shots:counters(end,1-club,"kick_count")-self.teams[1-club].shots,
                opponent_corners:counters(end,1-club,"corner_count")-self.teams[1-club].corners,players};
        }
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_basis_roundtrip_matches_original_metrics_and_rejects_reordered_players() {
        let initial:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let basis=MetricBasis::capture(&initial).unwrap();
        let basis:MetricBasis=serde_json::from_value(serde_json::to_value(&basis).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(basis.between(&initial).unwrap()).unwrap(),serde_json::to_value(super::super::between(&initial,&initial).unwrap()).unwrap());
        let mut wrong=initial.clone();wrong.contact_context.restarts[0].roster.as_mut().unwrap().players.swap(0,1);
        assert!(basis.between(&wrong).is_err());
    }
    #[test]
    fn starting_basis_preserves_injury_floor_and_side_swap_accounting() {
        let mut initial:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        initial.contact_context.restarts[0].roster.as_mut().unwrap().players[0].put("trauma_recover",Value::Number(7.)).unwrap();
        let basis=MetricBasis::capture(&initial).unwrap();
        let mut end=initial.clone();
        let roster=end.contact_context.restarts[0].roster.as_mut().unwrap();
        roster.players[0].put("trauma_recover",Value::Number(4.)).unwrap();
        roster.players[1].put("trauma_recover",Value::Number(5.)).unwrap();
        roster.score+=2.;roster.active[0].energy-=17.;
        let stats=roster.statistics.as_mut().unwrap();
        stats.players.resize(roster.players.len(),Value::Object(vec![]));
        for key in ["goal","pass","save","capture","card1","card2"] {stats.players[0].put(key,Value::Number(2.)).unwrap();}
        end.contact_context.restarts.swap(0,1);end.sides.swap(0,1);
        let compact=basis.between(&end).unwrap();
        assert_eq!(serde_json::to_value(&compact).unwrap(),serde_json::to_value(super::super::between(&initial,&end).unwrap()).unwrap());
        assert_eq!(compact[0].added_injury_days,5.);assert_eq!(compact[0].goals_scored,2.);
        assert_eq!(compact[0].energy_spent,17.);assert_eq!(compact[0].assists,2.);
        assert_eq!(compact[0].red_cards,2.);
    }
}
