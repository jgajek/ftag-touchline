//! Read-only manager facts and transactional payment in cloned match state.
use crate::{editor::Session,format::Result,manager_motivation::{self as rules,Kind,HumanFacts},
    motivation_effects::Motivation,roster::Value};
use serde::{Deserialize,Serialize};

#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Account {
    pub eligible:bool,pub competition:String,pub national_team:bool,
    pub levels:[u8;4],pub fame:Vec<u16>,pub national_reputation:f32,
    pub important_used:[f32;2],pub difficult_start:bool,pub easy_start:bool,
    pub processed:[bool;2],pub selected:[Option<Motivation>;2],
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Payment {pub kind:Option<Kind>,pub cost:f32,pub currency:rules::Currency,
    /// The captured game already paid; cost is additional spending only.
    #[serde(default,skip_serializing_if="is_false")] pub already_paid:bool}
fn is_false(value:&bool)->bool {!*value}
#[derive(Serialize)]
pub struct CapturedAccount {
    pub account:Account,pub owner_team:u32,pub current_motivation:Option<Value>,pub ai_eligible:bool,
}
fn scalar(object:&Value,key:&str)->Result<f32> {
    match object.member(key) {None|Some(Value::Null)=>Ok(0.),Some(v)=>v.number()}
}
fn config_flag(config:&Value,key:&str)->Result<bool> {
    let defaults:serde_json::Value=serde_json::from_str(include_str!("../data/dressing_room.json")).map_err(|e|e.to_string())?;
    let value=config.member(key).map(Value::number).transpose()?.unwrap_or_else(||defaults["config_defaults"][key].as_f64().unwrap() as f32);
    if !matches!(value,0.|1.) {return Err(format!("Invalid manager configuration {key}"));}
    Ok(value!=0.)
}
/// Use the active profile's abilities/resources for a fresh virtual match.
/// Current saved team motivation is returned separately, never refunded or
/// silently inherited as a free talk by a new hypothetical fixture.
pub fn from_save(session:&Session,competition:&str,national_team:bool)->Result<CapturedAccount> {
    let s=&session.save;
    let read=|id|crate::simulation_save::session_value(session,id,0);
    // The manager links into the entire club/history graph. Decode only the
    // decision inputs, preserving bounded read cost and avoiding graph cycles.
    let mut fields=vec![];
    for key in ["ability","rep","motivating"] {
        if let Ok(id)=s.field(session.manager,key) {fields.push((key.into(),read(id)?));}
    }
    let manager=Value::Object(fields);
    let config=read(*s.roots.get("config").ok_or("Missing manager configuration")?)?;
    let hotseat=config_flag(&config,"hotseat")?;
    let settings=crate::simulation_save::campaign_settings(session)?;
    let mut levels=[0;4];
    if let Some(abilities)=manager.member("ability") {
        for (i,key) in ["yell","inspire","relax","important"].iter().enumerate() {
            let rank=scalar(abilities,key)?;
            if rank<0. || rank.fract()!=0. {return Err("Invalid saved manager ability rank".into());}
            // ability_level caps the raw profile rank at the installed maximum.
            levels[i]=rank.min(3.) as u8;
        }
    }
    let fame=s.vector(s.field(session.manager,"reputation")?)?.into_iter().map(|v| {
        if v.is_finite() && v.fract()==0. && (0. ..1000.).contains(&v) {Ok(v as u16)}
        else {Err("Invalid saved fame digit".into())}
    }).collect::<Result<Vec<_>>>()?;
    let used=manager.member("motivating");
    let important_used=["important","important_nation"].map(|key|used.map(|v|scalar(v,key)).transpose().map(|v|v.unwrap_or(0.)));
    let [club,nation]=important_used;
    let account=Account {eligible:!hotseat,competition:competition.into(),national_team,levels,fame,
        national_reputation:scalar(&manager,"rep")?,important_used:[club?,nation?],
        difficult_start:settings.difficult_start,easy_start:settings.easy_start,
        processed:[false;2],selected:[None;2]};
    account.validate()?;
    let own=if national_team {s.field(session.manager,"national_team")?} else {session.team};
    let current_motivation=s.field(own,"motivation").ok().map(read).transpose()?;
    Ok(CapturedAccount {account,owner_team:s.follow(own)?,current_motivation,
        ai_eligible:!hotseat && config_flag(&config,"ai_motivation")?})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn account()->Account {Account {eligible:true,competition:"third".into(),national_team:false,
        levels:[3;4],fame:vec![0,1],national_reputation:30.,important_used:[0.;2],
        difficult_start:false,easy_start:false,processed:[false;2],selected:[None;2]}}
    #[test]
    fn observed_paid_kickoff_does_not_spend_or_increment_use_again() {
        for national in [false,true] {for kind in [Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important] {
            let mut after=account();after.national_team=national;
            after.fame=vec![0];after.national_reputation=0.;after.important_used=[1.,1.];
            let (adopted,payment)=after.adopt_kickoff(Motivation{id:kind,level:2}).unwrap();
            assert!(payment.already_paid);assert_eq!(payment.cost,0.);
            assert_eq!(adopted.fame,after.fame);assert_eq!(adopted.national_reputation,0.);
            assert_eq!(adopted.important_used,[1.,1.]);assert!(adopted.adopt_kickoff(Motivation{id:kind,level:2}).is_err());
            let (halftime,payment)=adopted.commit(2,None).unwrap();assert!(!payment.already_paid);
            assert_eq!(halftime.selected[1].is_some(),kind==Kind::Important);
        }}
        let original=account();
        assert!(original.adopt_kickoff(Motivation{id:Kind::Important,level:1}).is_err());
        assert!(original.adopt_kickoff(Motivation{id:Kind::Yell,level:3}).is_err());
    }
    #[test]
    fn exact_fame_borrow_and_two_payments_survive_serialization() {
        let original=account();
        let (first,pay)=original.commit(1,Some(Kind::Yell)).unwrap();
        assert_eq!(pay.cost,5.);assert_eq!(first.fame,vec![995]);
        let resumed:Account=serde_json::from_str(&serde_json::to_string(&first).unwrap()).unwrap();
        assert!(resumed.commit(1,Some(Kind::Yell)).is_err());
        let (second,pay)=resumed.commit(2,Some(Kind::Inspire)).unwrap();
        assert_eq!(pay.cost,5.);assert_eq!(second.fame,vec![990]);
        assert_eq!(original.fame,vec![0,1]);assert_eq!(original.processed,[false;2]);
    }
    #[test]
    fn important_is_paid_once_and_retained_without_a_halftime_replacement() {
        let (first,pay)=account().commit(1,Some(Kind::Important)).unwrap();
        assert_eq!(pay.cost,8.);assert_eq!(first.important_used,[1.,0.]);
        assert!(first.commit(2,Some(Kind::Relax)).is_err());
        let (second,pay)=first.commit(2,None).unwrap();
        assert_eq!(pay.cost,0.);assert_eq!(second.fame,first.fame);
        assert_eq!(second.selected[1].unwrap().id,Kind::Important);
    }
    #[test]
    fn season_limits_and_national_reputation_are_separate_from_club_fame() {
        let mut original=account();original.national_team=true;original.important_used=[1.,0.];
        let (next,pay)=original.commit(1,Some(Kind::Important)).unwrap();
        assert_eq!(pay.currency,rules::Currency::NationalReputation);
        assert_eq!(next.national_reputation,22.);assert_eq!(next.fame,original.fame);
        assert_eq!(next.important_used,[1.,1.]);
    }
    #[test]
    fn unavailable_choices_and_out_of_order_boundaries_do_not_modify_account() {
        let mut original=account();original.fame=vec![4];
        let before=serde_json::to_value(&original).unwrap();
        assert!(original.commit(1,Some(Kind::Yell)).is_err());
        assert!(original.commit(2,None).is_err());
        assert_eq!(serde_json::to_value(&original).unwrap(),before);
        let (declined,_)=original.commit(1,None).unwrap();
        assert!(declined.commit(1,None).is_err());
        assert!(declined.commit(2,Some(Kind::Important)).is_err());
    }
    #[test]
    fn large_native_fame_never_rounds_through_floating_point() {
        let mut original=account();original.fame=vec![0,0,0,0,0,0,0,1];
        let (next,_)=original.commit(1,Some(Kind::Yell)).unwrap();
        assert_eq!(next.fame,vec![995,999,999,999,999,999,999]);
    }
}
impl Account {
    /// Adopt an observed paid kickoff without reconstructing or refunding the
    /// historical balance. The native dialog already incremented Important use.
    pub(crate) fn adopt_kickoff(&self,m:Motivation)->Result<(Self,Payment)> {
        self.validate()?;
        if !self.eligible || self.processed!=[false,false] || self.selected.iter().any(Option::is_some)
            || m.level>2 || (m.id==Kind::Important && self.important_used[usize::from(self.national_team)]==0.) {
            return Err("Invalid captured paid kickoff talk".into());
        }
        let mut next=self.clone();next.processed[0]=true;next.selected[0]=Some(m);
        Ok((next,Payment{kind:Some(m.id),cost:0.,currency:if self.national_team {
            rules::Currency::NationalReputation}else{rules::Currency::Fame},already_paid:true}))
    }
    pub fn validate(&self)->Result<()> {
        if self.levels.iter().any(|v|*v>3) || self.fame.iter().any(|v|*v>=1000)
            || !self.national_reputation.is_finite() || self.important_used.iter().any(|v|!v.is_finite())
            || (self.processed[1] && !self.processed[0]) {
            return Err("Invalid captured manager account".into());
        }
        if self.fame.len()>1 && self.fame.last()==Some(&0) {return Err("Noncanonical native fame digits".into());}
        Ok(())
    }
    /// Quote-only resource scalar: balances above one native digit use the
    /// lower bound 1000, exceeding every installed talk cost. The exact vector
    /// remains in fame and is used for subtraction, never this scalar.
    pub fn facts(&self,half:u8)->Result<HumanFacts> {
        self.validate()?;
        if ![1,2].contains(&half) {return Err("Invalid manager half".into());}
        let balance=if self.national_team {self.national_reputation as f64}
            else if self.fame.len()>1 {1000.}else{self.fame.first().copied().unwrap_or(0) as f64};
        Ok(HumanFacts {eligible:self.eligible,competition:self.competition.clone(),halftime:half==2,
            national_team:self.national_team,levels:self.levels,important_used:self.important_used[usize::from(self.national_team)]!=0.,
            already_applied:self.processed[half as usize-1] || (half==2 && self.selected[0].is_some_and(|m|m.id==Kind::Important)),
            difficult_start:self.difficult_start,easy_start:self.easy_start,resources:balance})
    }
    /// No-op/decline is still a processed boundary. Important carries through
    /// halftime without a second payment; explicit replacement there is illegal.
    pub fn commit(&self,half:u8,kind:Option<Kind>)->Result<(Self,Payment)> {
        let facts=self.facts(half)?;let index=half as usize-1;
        if self.processed[index] || (half==2 && !self.processed[0]) {return Err("Manager boundary already processed or out of order".into());}
        let mut next=self.clone();
        let currency=if self.national_team {rules::Currency::NationalReputation}else{rules::Currency::Fame};
        let mut cost=0.;
        if let Some(kind)=kind {
            let quote=rules::human_options(&facts)?.into_iter().find(|o|o.kind==kind).unwrap();
            if let Some(reason)=quote.unavailable {return Err(format!("Unavailable manager choice: {reason:?}"));}
            cost=quote.cost;
            if self.national_team {next.national_reputation-=cost;}
            else {next.subtract_fame(cost)?;}
            if kind==Kind::Important {next.important_used[usize::from(self.national_team)]+=1.;}
            next.selected[index]=Some(Motivation {id:kind,level:quote.level-1});
        } else if half==2 && self.selected[0].is_some_and(|m|m.id==Kind::Important) {
            next.selected[1]=self.selected[0];
        }
        next.processed[index]=true;next.validate()?;
        Ok((next,Payment {kind,cost,currency,already_paid:false}))
    }
    fn subtract_fame(&mut self,cost:f32)->Result<()> {
        if !cost.is_finite() || cost.fract()!=0. || !(0. ..1000.).contains(&cost) {
            return Err("Unsupported native motivation payment amount".into());
        }
        let mut borrow=cost as i32;
        for digit in &mut self.fame {
            let v=*digit as i32-borrow;
            if v<0 {*digit=(v+1000) as u16;borrow=1;}else{*digit=v as u16;borrow=0;break;}
        }
        if borrow!=0 {return Err("Insufficient native fame".into());}
        while self.fame.len()>1 && self.fame.last()==Some(&0) {self.fame.pop();}
        Ok(())
    }
}
