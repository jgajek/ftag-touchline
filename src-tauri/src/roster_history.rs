//! field_changes.get_play_history: loaded placement segments in native order.
use crate::{format::Result,roster::{Capture,Value}};

#[derive(Clone,Debug,PartialEq,serde::Serialize)]
pub struct Segment {pub duration:f32,pub placement:[f32;2]}

pub fn segments(roster:&Capture,id:usize)->Result<Vec<Segment>> {
    if id>=roster.players.len() {return Err("Invalid playing-history player".into());}
    let Value::Object(backups)=roster.replacement.required("backup")? else {
        return Err("Expected native replacement backups".into());
    };
    let mut result=vec![];
    let mut playing=false;
    let mut position=[0.;2];
    let mut start=0_f32;
    for (_,backup) in backups {
        let loaded=backup.required("loaded")?;
        if matches!(loaded,Value::Null) {continue;}
        let time=loaded.number()?;
        if !time.is_finite() || !(0. ..=1.).contains(&time) {return Err("Invalid playing-history time".into());}
        let Value::Object(placements)=backup.required("placement")? else {
            return Err("Expected native backup placements".into());
        };
        let Value::Vector(p)=&placements.get(id).ok_or("Missing native backup player")?.1 else {
            return Err("Expected native backup position".into());
        };
        if p.len()!=2 || p.iter().any(|v|!v.is_finite()) {return Err("Invalid native backup position".into());}
        let p=[p[0],p[1]];
        if p[1]>=0. {
            if playing && position!=p {
                result.push(Segment {duration:time-start,placement:position});
                start=time;position=p;
            }
            if !playing {playing=true;start=time;position=p;}
        } else if playing {
            result.push(Segment {duration:time-start,placement:position});playing=false;
        }
    }
    if playing {result.push(Segment {duration:1.-start,placement:position});}
    if result.iter().any(|s|s.duration<0.) {return Err("Native playing history runs backwards".into());}
    Ok(result)
}

pub fn played_fraction(roster:&Capture,id:usize)->Result<f32> {
    Ok(segments(roster,id)?.iter().fold(0_f32,|sum,s|sum+s.duration))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_forecast::tests::Input;
    #[test]
    fn native_loaded_histories_match_fulltime_participation_for_both_squads() {
        let before:Input=serde_json::from_str(include_str!(
            "../../tests/fixtures/native-continuous-minute86-after.json")).unwrap();
        let after:Input=serde_json::from_str(include_str!(
            "../../tests/fixtures/native-continuous-fulltime-after.json")).unwrap();
        for side in 0..2 {
            let roster=before.contact_context.restarts[side].roster.as_ref().unwrap();
            let statistics=after.contact_context.restarts[side].roster.as_ref().unwrap().statistics.as_ref().unwrap();
            for id in 0..roster.players.len() {
                let observed=statistics.players.get(id).and_then(|p|p.member("play"))
                    .filter(|v|!matches!(v,Value::Null)).map(|v|v.number().unwrap()).unwrap_or(0.);
                assert_eq!(played_fraction(roster,id).unwrap(),observed,"physical side {side}, campaign player {id}");
            }
        }
    }
}
