//! Native date and standings inputs for opponent setup. No RNG is consumed.
use crate::{format::Result,roster::Value};
use serde::{Deserialize,Serialize};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Date {pub year:i32,pub month:u8,pub day:u8}
impl Date {
    pub fn from_value(value:&Value)->Result<Self> {
        let part=|key:&str|->Result<i32> {
            let n=value.required(key)?.number()?;
            if n.fract()!=0. || !(0. ..=1_000_000.).contains(&n) {return Err("Invalid native calendar date part".into());}
            Ok(n as i32)
        };
        let (year,month,day)=(part("year")?,part("month")?,part("day")?);
        if !(1..=12).contains(&month) || year<1 || day<1 || day>Self::month_days(year,month as u8) {
            return Err("Invalid native calendar date".into());
        }
        Ok(Self{year,month:month as u8,day:day as u8})
    }
    fn leap(year:i32)->bool {year%400==0 || (year%4==0 && year%100!=0)}
    fn month_days(year:i32,month:u8)->i32 {
        if month==2 && Self::leap(year) {29} else {[31,28,31,30,31,30,31,31,30,31,30,31][month as usize-1]}
    }
    fn ordinal(self)->Result<i64> {
        if self.year<1 || self.year>1_000_000 || !(1..=12).contains(&self.month)
            || self.day<1 || self.day as i32>Self::month_days(self.year,self.month) {return Err("Invalid native calendar date".into());}
        let year=self.year as i64-1;
        Ok(365*year+year/4-year/100+year/400+
            (1..self.month).map(|m|Self::month_days(self.year,m) as i64).sum::<i64>()+self.day as i64)
    }
    /// DayDifference(current,last): signed integer days, then native f32.
    /// The builtin ignores dayOfWeek and time-of-day metadata.
    pub fn difference(self,last:Self)->Result<f32> {Ok((self.ordinal()?-last.ordinal()?) as i32 as f32)}
}

#[derive(Clone,Default)]
struct Counter {points:f32,goals:f32,missed:f32,won:f32,away_won:f32,away_lost:f32,away_goals:f32,red:f32,yellow:f32}
impl Counter {
    fn key(&self)->String {format!("s={:04} gd={:04} g={:04} won={:02} won={:02} lost={:02}",
        self.points as i32,(self.goals-self.missed+5000.) as i32,self.goals as i32,
        self.won as i32,self.away_won as i32,(99.-self.away_lost) as i32)}
}
#[derive(Clone)]
struct Match {teams:[i32;2],score:[i32;2],yellow:[i32;2],red:[i32;2]}
fn array(v:&Value)->Result<&[(String,Value)]> {match v {Value::Object(v)|Value::Table(v)=>Ok(v),_=>Err("Invalid native standings array".into())}}
fn integer(v:f32)->Result<i32> {
    if !v.is_finite() || v.fract()!=0. || v.abs()>1_000_000. {return Err("Invalid native standings number".into());} Ok(v as i32)
}
fn vector(v:&Value)->Result<Vec<i32>> {
    match v {
        Value::Vector(v)=>v.iter().map(|v|integer(*v)).collect(),
        Value::Object(v)=>v.iter().map(|(_,v)|integer(v.number()?)).collect(),
        _=>Err("Invalid native standings vector".into()),
    }
}
fn pair(v:&Value)->Result<[i32;2]> {vector(v)?.try_into().map_err(|_|"Expected native two-team result vector".into())}
fn collect_results(status:&Value)->Result<Vec<Match>> {
    let mut matches=vec![];
    for (_,tour) in array(status.required("results")?)? {
        if !tour.truthy() {continue;}
        for (_,r) in array(tour)? {
            if !r.truthy() {continue;}
            let optional=|key:&str|->Result<[i32;2]> {r.member(key).map(pair).transpose().map(|v|v.unwrap_or([0,0]))};
            let score=pair(r.required("score")?)?;
            if score.iter().any(|s|*s<0) {return Err("Invalid native match score".into());}
            matches.push(Match{teams:pair(r.required("teams")?)?,score,yellow:optional("card1")?,red:optional("card2")?});
        }
    }
    Ok(matches)
}
fn accumulate(refs:&[i32],matches:&[Match],only:Option<&[i32]>)->Result<Vec<Counter>> {
    let mut table=vec![Counter::default();refs.len()];
    for r in matches {
        if only.is_some_and(|ids|!r.teams.iter().all(|id|ids.contains(id))) {continue;}
        let indices=r.teams.map(|id|refs.iter().position(|v|*v==id).ok_or("Match club is absent from native standings"));
        let [home,away]=indices;let (home,away)=(home?,away?);
        if home==away {return Err("Native match has duplicate clubs".into());}
        match r.score[0].cmp(&r.score[1]) {
            std::cmp::Ordering::Greater=>{table[home].points+=3.;table[home].won+=1.;table[away].away_lost+=1.;},
            std::cmp::Ordering::Less=>{table[away].points+=3.;table[away].won+=1.;table[away].away_won+=1.;},
            std::cmp::Ordering::Equal=>{table[home].points+=1.;table[away].points+=1.;},
        }
        for side in 0..2 {
            let index=[home,away][side];let info=&mut table[index];
            info.goals+=r.score[side] as f32;info.missed+=r.score[1-side] as f32;
            info.yellow+=r.yellow[side] as f32;info.red+=r.red[side] as f32;
        }
        table[away].away_goals+=r.score[1] as f32;
    }
    Ok(table)
}
/// association.sortTable(reverse=1), rebuilt from all completed results.
/// Native keys are formatted strings, including head-to-head and card ties;
/// final equal records prefer the original status.teamRef order.
pub fn sorted_clubs(status:&Value)->Result<Vec<i32>> {
    let refs=vector(status.required("teamRef")?)?;
    if refs.len()!=array(status.required("table")?)?.len() || refs.iter().any(|id|*id<0)
        || refs.iter().enumerate().any(|(i,id)|refs[..i].contains(id)) {
        return Err("Invalid native league table identity/size".into());
    }
    let matches=collect_results(status)?;
    let table=accumulate(&refs,&matches,None)?;
    let mut keys:Vec<_>=table.iter().map(Counter::key).collect();
    let mut index:Vec<_>=(0..refs.len()).collect();index.sort_by(|a,b|keys[*a].cmp(&keys[*b]));
    let mut start=0;
    while start<index.len() {
        let mut end=start+1;
        while end<index.len() && keys[index[end]]==keys[index[start]] {end+=1;}
        if end-start>1 {
            let group:Vec<_>=index[start..end].iter().map(|i|refs[*i]).collect();
            let head=accumulate(&refs,&matches,Some(&group))?;
            for &i in &index[start..end] {
                let h=&head[i];let c=&table[i];
                keys[i]+= &format!(" s={:04} gd={:04} g={:04} g={:04} c2={:02} c1={:02} #{:02}",
                    h.points as i32,(h.goals-h.missed+5000.) as i32,h.goals as i32,h.away_goals as i32,
                    (99.-c.red) as i32,(99.-c.yellow) as i32,99-i as i32);
            }
        }
        start=end;
    }
    index.sort_by(|a,b|keys[*a].cmp(&keys[*b]));index.reverse();
    Ok(index.into_iter().map(|i|refs[i]).collect())
}
/// find_df_preset_simple: p0 is the human opponent's sorted position, p1 the
/// AI club's. A club outside the selected division retains native indexof=-1.
pub fn standings_preset(human_position:i32,ai_position:i32,capacity:f32)->Result<usize> {
    if !capacity.is_finite() || capacity<=0. || human_position< -1 || ai_position< -1 {return Err("Invalid native defense-preset standings".into());}
    let d=(human_position as f32-ai_position as f32)/capacity;
    Ok(if d< -0.7 {4} else if d< -0.4 {3} else if d<0. {2} else if d<0.7 {1} else {0})
}
/// Nonleague branch uses exact equality, not difference ranges or rounding.
pub fn power_preset(human_power:f32,ai_power:f32)->Result<usize> {
    if !human_power.is_finite() || !ai_power.is_finite() {return Err("Invalid native defense-preset power".into());}
    Ok(if human_power>=ai_power {4} else if human_power==ai_power-1. {3}
        else if human_power==ai_power-2. {2} else if human_power==ai_power-3. {1} else {0})
}

#[derive(Serialize)]
pub struct Standings {
    pub division:String,pub capacity:f32,pub sorted_country_indices:Vec<i32>,
    pub human_position:i32,pub ai_position:i32,
    #[serde(skip_serializing)]
    pub(crate) native_points:[Option<f32>;2],
}
#[derive(Serialize)]
pub struct SavedContext {
    pub day:Date,pub last_match:Option<Date>,pub days_since_last_match:Option<f32>,
    pub defense_preset:usize,pub standings:Standings,
    #[serde(skip_serializing)]
    pub(crate) day_value:Value,
}
/// Resolve a hypothetical domestic fixture's human-owner country. Uses actual
/// country/teamRef identity and results; no club-name or record-order guesses.
/// This does not assert that this pairing is the next scheduled fixture.
pub fn from_save(save:&crate::format::Save,teams:[u32;2])->Result<SavedContext> {
    from_save_for_fixture(save,teams,false)
}
fn fixture_dates(save:&crate::format::Save,ai:u32)->Result<(Date,Option<Date>,Option<f32>,Value)> {
    let field=|id:u32,key:&str|save.field(save.follow(id)?,key).and_then(|id|save.follow(id));
    let decode=|id:u32|crate::simulation_save::value(save,id,0);
    let campaign=*save.roots.get("campaign").ok_or("Missing campaign calendar")?;
    let day_value=decode(field(field(campaign,"calendar")?,"world")?)?;
    let day=Date::from_value(&day_value)?;
    let last_match=save.field(ai,"last_match").ok().map(|id|decode(id).and_then(|v|Date::from_value(&v))).transpose()?;
    let days_since_last_match=last_match.map(|last|day.difference(last)).transpose()?;
    Ok((day,last_match,days_since_last_match,day_value))
}
/// Nonleague setup reads dates and team powers; it does not call sortTable.
/// Leave league identities/points unavailable, so this context cannot certify
/// a domestic manager calculation or manufacture a league table.
pub(crate) fn from_save_nonleague(save:&crate::format::Save,teams:[u32;2])->Result<SavedContext> {
    let [human,ai]=teams.map(|id|save.follow(id));let (human,ai)=(human?,ai?);
    if human==ai {return Err("Choose two different clubs".into());}
    let (day,last_match,days_since_last_match,day_value)=fixture_dates(save,ai)?;
    Ok(SavedContext{day,last_match,days_since_last_match,day_value,defense_preset:0,
        standings:Standings{division:String::new(),capacity:0.,sorted_country_indices:vec![],
            human_position:-1,ai_position:-1,native_points:[None,None]}})
}
/// Native generateTable initializes capacity zero-counter rows. For an
/// explicit virtual opener no results have been played; schedule generation,
/// promotion/relegation and campaign startup are outside the fixture contract.
fn opener_status(status:&Value,capacity:f32)->Result<Value> {
    let count=integer(capacity)?;
    if !(1..=24).contains(&count) {return Err("Invalid native league opener capacity".into());}
    let refs=vector(status.required("teamRef")?)?;
    if refs.len()!=count as usize {return Err("Native league opener membership differs from capacity".into());}
    Ok(Value::Object(vec![
        ("teamRef".into(),Value::Vector(refs.iter().map(|v|*v as f32).collect())),
        ("table".into(),Value::Object((0..count).map(|_|(String::new(),Value::Null)).collect())),
        ("results".into(),Value::Object(vec![])),
    ]))
}
pub(crate) fn from_save_for_fixture(save:&crate::format::Save,teams:[u32;2],season_start:bool)->Result<SavedContext> {
    use crate::format::Value as Saved;
    let field=|id:u32,key:&str|save.field(save.follow(id)?,key).and_then(|id|save.follow(id));
    let decode=|id:u32|crate::simulation_save::value(save,id,0);
    let teams=teams.map(|id|save.follow(id));let [human,ai]=teams;let (human,ai)=(human?,ai?);
    if human==ai {return Err("Choose two different clubs".into());}
    let campaign=*save.roots.get("campaign").ok_or("Missing campaign calendar")?;
    let (day,last_match,days_since_last_match,day_value)=fixture_dates(save,ai)?;
    let country=save.string(field(human,"country")?)?;
    let country_record=save.roots.get("world").map(|world|
        crate::simulation_context::country_record(save,*world,&country)).transpose()?.flatten();
    let (team_list,levels)=if let Some(root)=country_record {
        (field(root,"teams")?,field(field(root,"league")?,"levels")?)
    } else {
        // Older save layout; membership below must still prove the country.
        (field(campaign,"teams")?,field(field(campaign,"association")?,"levels")?)
    };
    let Saved::Map(clubs,_)=save.value(team_list)? else {return Err("Invalid preparation country clubs".into());};
    let clubs=clubs.iter().map(|id|save.follow(*id)).collect::<Result<Vec<_>>>()?;
    let human_index=clubs.iter().position(|id|*id==human).ok_or("Human club absent from preparation country")? as i32;
    let ai_index=clubs.iter().position(|id|*id==ai).map_or(-1,|i|i as i32);
    let Saved::Map(levels,names)=save.value(levels)? else {return Err("Invalid preparation divisions".into());};
    for (level,name) in levels.iter().zip(names) {
        let capacity=save.number(field(*level,"capacity")?)?;
        if capacity==0. {continue;}
        let status=decode(field(*level,"status")?)?;
        if !vector(status.required("teamRef")?)?.contains(&human_index) {continue;}
        let status=if season_start {
            if !vector(status.required("teamRef")?)?.contains(&ai_index) {
                return Err("A virtual league opener requires both clubs in the same saved division; choose a cup for other pairings".into());
            }
            opener_status(&status,capacity)?
        } else {
            if matches!(status.member("table"),None|Some(Value::Null)) {
                return Err("This league has no saved standings. Choose a virtual season opener or a cup fixture".into());
            }
            status
        };
        let sorted=sorted_clubs(&status)?;
        let refs=vector(status.required("teamRef")?)?;
        let totals=accumulate(&refs,&collect_results(&status)?,None)?;
        let native_points=[human_index,ai_index].map(|id|refs.iter().position(|v|*v==id).map(|i|totals[i].points));
        let human_position=sorted.iter().position(|id|*id==human_index).map_or(-1,|i|i as i32);
        let ai_position=sorted.iter().position(|id|*id==ai_index).map_or(-1,|i|i as i32);
        let defense_preset=standings_preset(human_position,ai_position,capacity)?;
        return Ok(SavedContext{day,last_match,days_since_last_match,defense_preset,day_value,
            standings:Standings{division:name.clone(),capacity,sorted_country_indices:sorted,human_position,ai_position,native_points}});
    }
    Err("Human club has no native domestic standings for opponent preparation".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(v:Vec<(&str,Value)>)->Value {Value::Object(v.into_iter().map(|(k,v)|(k.into(),v)).collect())}
    fn status(refs:&[i32],results:Vec<Value>)->Value {object(vec![
        ("teamRef",Value::Vector(refs.iter().map(|n|*n as f32).collect())),
        // sortTable rebuilds counters; the saved table is only its size source.
        ("table",Value::Object(refs.iter().map(|_|("".into(),Value::Null)).collect())),
        ("results",Value::Object(vec![("".into(),Value::Object(results.into_iter().map(|v|("".into(),v)).collect()))]))])}
    fn result(h:i32,a:i32,score:[i32;2])->Value {object(vec![
        ("teams",Value::Vector(vec![h as f32,a as f32])),
        ("score",Value::Vector(score.map(|v|v as f32).to_vec()))])}
    fn date(year:i32,month:u8,day:u8)->Date {Date{year,month,day}}
    #[test]
    fn native_signed_day_difference_handles_leap_centuries_and_year_boundaries() {
        for (a,b,expected) in [(date(2027,3,5),date(2027,2,28),5.),
            (date(2028,3,1),date(2028,2,28),2.),(date(1900,3,1),date(1900,2,28),1.),
            (date(2000,3,1),date(2000,2,28),2.),(date(2028,1,2),date(2027,12,31),2.)] {
            assert_eq!(a.difference(b).unwrap(),expected);assert_eq!(b.difference(a).unwrap(),-expected);
        }
        assert!(date(2027,2,29).difference(date(2027,1,1)).is_err());
        assert!(date(2027,0,1).difference(date(2027,1,1)).is_err());
        let value=object(vec![("year",Value::Number(2027.)),("month",Value::Number(3.)),
            ("day",Value::Number(5.)),("dayOfWeek",Value::Number(900.))]);
        assert_eq!(Date::from_value(&value).unwrap(),date(2027,3,5));
    }
    #[test]
    fn standings_rebuild_results_and_preserve_original_order_for_equal_records() {
        assert_eq!(sorted_clubs(&status(&[8,2,5],vec![])).unwrap(),[8,2,5]);
        assert_eq!(sorted_clubs(&status(&[8,2,5],vec![result(2,8,[3,0]),result(5,8,[1,0])])).unwrap(),[2,5,8]);
        assert!(sorted_clubs(&status(&[8,8],vec![])).is_err());
        assert!(sorted_clubs(&status(&[8,2],vec![result(8,4,[1,0])])).is_err());
    }
    #[test]
    fn explicit_opener_uses_saved_membership_and_discards_played_results_without_mutation() {
        let old=status(&[8,2,5],vec![result(2,8,[3,0]),result(5,8,[1,0])]);
        let original=serde_json::to_value(&old).unwrap();
        assert_eq!(sorted_clubs(&old).unwrap(),[2,5,8]);
        let start=opener_status(&old,3.).unwrap();
        assert_eq!(sorted_clubs(&start).unwrap(),[8,2,5]);
        assert!(collect_results(&start).unwrap().is_empty());
        assert!(accumulate(&[8,2,5],&collect_results(&start).unwrap(),None).unwrap().iter().all(|r|r.points==0.));
        assert_eq!(serde_json::to_value(&old).unwrap(),original);
        let mut minimal=old.clone();minimal.put("table",Value::Null).unwrap();minimal.put("results",Value::Null).unwrap();
        assert_eq!(sorted_clubs(&opener_status(&minimal,3.).unwrap()).unwrap(),[8,2,5]);
        for capacity in [0.,2.,3.5,25.] {assert!(opener_status(&minimal,capacity).is_err());}
        assert!(sorted_clubs(&opener_status(&status(&[8,8,5],vec![]),3.).unwrap()).is_err());
    }
    #[test]
    fn head_to_head_breaks_equal_primary_stats_before_original_table_order() {
        let scores=[[0,0],[0,1],[0,0],[0,1],[1,1],[0,0],[0,2],[0,1],[1,1],[1,1],[0,2],[0,0]];
        let pairs:Vec<_>=(0..4).flat_map(|h|(0..4).filter(move|a|*a!=h).map(move|a|(h,a))).collect();
        let matches:Vec<_>=pairs.iter().zip(scores).map(|((h,a),s)|result(*h,*a,s)).collect();
        // Both 0 and 1 have 9 pts, GD +2, 4 goals, 2 wins, 2 away wins,
        // zero away losses. Their head-to-head points are 4 versus 1.
        assert_eq!(sorted_clubs(&status(&[1,0,2,3],matches)).unwrap(),[0,1,2,3]);
    }
    #[test]
    fn three_way_head_to_head_tie_uses_global_cards_then_original_order() {
        let mut matches=vec![result(0,1,[1,0]),result(1,2,[1,0]),result(2,0,[1,0])];
        matches[0].put("card1",Value::Vector(vec![2.,1.])).unwrap();
        assert_eq!(sorted_clubs(&status(&[0,1,2],matches)).unwrap(),[2,1,0]);
    }
    #[test]
    fn defense_presets_keep_strict_float_thresholds_and_missing_division_index() {
        for (human,ai,expected) in [(7,0,0),(6,0,1),(0,0,1),(0,1,2),(0,4,2),(0,5,3),(0,7,3),(0,8,4), (0,-1,1)] {
            assert_eq!(standings_preset(human,ai,10.).unwrap(),expected);
        }
        assert!(standings_preset(0,1,0.).is_err());
        for (human,ai,expected) in [(10.,10.,4),(9.,10.,3),(8.,10.,2),(7.,10.,1),(6.,10.,0),(7.5,10.,0)] {
            assert_eq!(power_preset(human,ai).unwrap(),expected);
        }
    }
}
