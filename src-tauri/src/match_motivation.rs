//! Native manager boundary dispatch for explicitly managed virtual fixtures.
use crate::{format::Result,roster::{Capture,Value},manager_account::{Account,Payment},
    manager_motivation::{self as rules,Kind},motivation_effects::{self,Motivation,Audit}};
use serde::{Deserialize,Serialize};

#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct LeagueFacts {pub tour:f32,pub capacity:f32,pub points:[f32;2]}
#[derive(Clone,Serialize,Deserialize)]
pub struct Boundary {pub half:u8,pub payment:Payment,pub ai_draws:Vec<u32>,pub effects:Vec<Audit>}
#[derive(Clone,Serialize,Deserialize)]
pub struct Context {
    pub account:Account,pub ai_eligible:bool,pub ai_team:Value,pub league:Option<LeagueFacts>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cup:Option<rules::CupFacts>,
    pub boundaries:Vec<Boundary>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub captured_kickoff:Option<Motivation>,
    /// Preserve the native field capture projection at later manager boundaries.
    #[serde(default,skip_serializing_if="is_false")]
    pub native_field_projection:bool,
    /// Shared immutable squads before field loading/effects. Never rolled
    /// backwards from paid or boosted players when trying another lineup.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub preparation:Option<std::sync::Arc<Preparation>>,
}
fn is_false(value:&bool)->bool {!*value}
#[derive(Clone,Serialize,Deserialize)]
pub struct Preparation {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub startup_tail:Option<crate::scheduled_startup::Tail>,
    pub base:Box<crate::simulation::State>,
    pub account:Account,pub ai_eligible:bool,pub ai_team:Value,pub league:Option<LeagueFacts>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cup:Option<rules::CupFacts>,
    pub kickoff:Option<Kind>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub captured_kickoff:Option<Motivation>,
    /// AI selection already ran before the action seed. Keep its exact result
    /// and roll audit, while quoting each candidate from the unpaid account.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub selected_ai:Option<Boundary>,
}
impl Preparation {
    pub(crate) fn kickoff_account(&self,kickoff:Option<Kind>)->Result<(Account,Payment)> {
        if let Some(m)=self.captured_kickoff {
            if kickoff!=Some(m.id) {return Err("The captured kickoff talk is already paid and cannot be replaced".into());}
            self.account.adopt_kickoff(m)
        }else{self.account.commit(1,kickoff)}
    }
    pub(crate) fn manager(self:&std::sync::Arc<Self>,kickoff:Option<Kind>)->Result<Context> {
        if self.captured_kickoff.is_some() {self.kickoff_account(kickoff)?;}
        let (account,boundaries)=if let Some(selected)=&self.selected_ai {
            if selected.half!=1 || !selected.effects.is_empty() || self.account.processed!=[false,false] {
                return Err("Invalid source-selected preparation template".into());
            }
            let (account,payment)=self.kickoff_account(kickoff)?;
            let mut boundary=selected.clone();boundary.payment=payment;
            (account,vec![boundary])
        }else{(self.account.clone(),vec![])};
        Ok(Context{account,ai_eligible:self.ai_eligible,ai_team:self.ai_team.clone(),
            league:self.league.clone(),cup:self.cup.clone(),boundaries,
            captured_kickoff:self.captured_kickoff,
            native_field_projection:self.selected_ai.is_some(),preparation:Some(self.clone())})
    }
}
fn choice(team:&Value)->Result<Option<Motivation>> {
    let Some(m)=team.member("motivation") else {return Ok(None);};
    let id=match m.required("id")?.text() {
        Some("yell")=>Kind::Yell,Some("inspire")=>Kind::Inspire,Some("relax")=>Kind::Relax,
        Some("important")=>Kind::Important,_=>return Err("Unknown native motivation choice".into()),
    };
    let level=m.required("level")?.number()?;
    if level.fract()!=0. || !(0. ..=2.).contains(&level) {return Err("Invalid native motivation level".into());}
    Ok(Some(Motivation {id,level:level as u8}))
}
fn native(choice:Motivation)->Value {
    Value::Object(vec![("id".into(),Value::Text(match choice.id {
        Kind::Yell=>"yell",Kind::Inspire=>"inspire",Kind::Relax=>"relax",Kind::Important=>"important",
    }.into())),("level".into(),Value::Number(choice.level as f64))])
}
fn install(roster:&mut Capture,choice:Option<Motivation>,legacy_metadata:bool)->Result<()> {
    let value=choice.map(native);
    roster.team_fields.retain(|(k,_)|k!="motivation");
    if legacy_metadata {if let Some(v)=&value {roster.team_fields.push(("motivation".into(),v.clone()));}}
    roster.reload.as_mut().ok_or("Missing manager reload context")?.motivation=value;Ok(())
}
impl Context {
    pub(crate) fn from_save(session:&crate::editor::Session,teams:[u32;2],tour:u32,competition:&str,
        standing:&crate::preparation_context::Standings,cup:Option<rules::CupFacts>)->Result<Self> {
        let captured=crate::manager_account::from_save(session,competition,false)?;
        if cup.is_none() && standing.division!=competition {return Err("Managed virtual fixture must use its native domestic competition".into());}
        if let Some(facts)=&cup {
            if crate::cup_fixture::family(competition)?!=facts.family || facts.lost_first_half {
                return Err("Invalid cup manager preparation facts".into());
            }
            rules::cup_chances(facts)?;
        }
        let league=if cup.is_some() {None}else{match standing.native_points {
            [Some(a),Some(b)]=>Some(LeagueFacts {tour:tour as f32,capacity:standing.capacity,points:[a,b]}),_=>None,
        }};
        let mut fields=vec![];
        if let Ok(id)=session.save.field(teams[1],"ai_motivation") {
            fields.push(("ai_motivation".into(),crate::simulation_save::session_value(session,id,0)?));
        }
        Ok(Self {account:captured.account,ai_eligible:captured.ai_eligible,
            ai_team:Value::Object(fields),league,cup,boundaries:vec![],captured_kickoff:None,native_field_projection:false,preparation:None})
    }
    /// Only the observed-planning path inherits a talk already purchased in the
    /// actual game. Fresh hypothetical fixtures retain their unpaid contract.
    pub(crate) fn preserve_captured_kickoff(&mut self,session:&crate::editor::Session,team:u32)->Result<()> {
        let captured=crate::manager_account::from_save(session,&self.account.competition,self.account.national_team)?;
        if captured.owner_team!=session.save.follow(team)? {return Err("Captured manager talk belongs to a different club".into());}
        if let Some(m)=captured.current_motivation.filter(Value::truthy) {
            let selected=choice(&Value::Object(vec![("motivation".into(),m)]))?.ok_or("Missing captured talk")?;
            self.account.adopt_kickoff(selected)?;
            self.captured_kickoff=Some(selected);
        }
        Ok(())
    }
    /// Select before field loading so new players initialize Relax/Important
    /// fields correctly. rosters are in physical order; choices remain club IDs.
    pub fn prepare(&mut self,rosters:&mut[Capture],sides:[u8;2],half:u8,human:Option<Kind>,score:[f32;2],
        generator:&mut crate::draw_forecast::Generator)->Result<()> {
        let mut next=self.clone();let mut squads=rosters.to_vec();let mut global=generator.clone();
        next.select(half,human,score,&mut global)?;
        next.install_prepared(&mut squads,sides,half,!next.native_field_projection)?;
        for (target,source) in rosters.iter_mut().zip(squads) {*target=source;}
        *generator=global;*self=next;Ok(())
    }
    /// Selection/payment may precede the action seed and presentation callbacks.
    /// Keep it separate from later field loading; replaying it there would
    /// charge the human and consume AI selection rolls a second time.
    pub(crate) fn select(&mut self,half:u8,human:Option<Kind>,score:[f32;2],
        generator:&mut crate::draw_forecast::Generator)->Result<()> {
        if ![1,2].contains(&half)
            || self.cup.is_some() && self.league.is_some()
            || self.boundaries.len()!=half as usize-1 || self.boundaries.iter().any(|b|b.effects.len()!=2) {
            return Err("Invalid manager selection boundary".into());
        }
        let mut next=self.clone();
        let (account,payment)=if half==1 && next.captured_kickoff.is_some() {
            let selected=next.captured_kickoff.unwrap();
            if human.is_some_and(|kind|kind!=selected.id) {return Err("The captured kickoff talk is already paid and cannot be replaced".into());}
            next.account.adopt_kickoff(selected)?
        }else{next.account.commit(half,human)?};
        let mut ai=next.ai_team.clone();
        // complete_match removes temporary choices before the halftime dialog.
        if half==2 && choice(&ai)?.is_some_and(|m|m.id!=Kind::Important) {ai.delete("motivation")?;}
        let active=next.ai_eligible && ai.member("ai_motivation").is_some_and(Value::truthy)
            && !(half==2 && choice(&ai)?.is_some_and(|m|m.id==Kind::Important));
        let chances=if active {
            if let Some(cup)=&next.cup {
                if next.league.is_some() {return Err("Manager context cannot combine cup and league facts".into());}
                let mut facts=cup.clone();facts.lost_first_half=half==2 && score[1]<score[0];
                rules::cup_chances(&facts)?
            }else{
                let league=next.league.as_ref().ok_or("Native AI motivation needs both opponents' domestic table facts")?;
                rules::league_chances(league.tour,league.capacity,league.points,half==2 && score[1]<score[0])?
            }
        }else{rules::Chances {ordinary:0.,important:0.}};
        let selected=rules::select_ai(&ai,rules::AiFacts {eligible:next.ai_eligible,debug_mode:false,half,chances},generator)?;
        next.account=account;next.ai_team=selected.team;
        next.boundaries.push(Boundary {half,payment,ai_draws:selected.raw,effects:vec![]});
        *generator=selected.generator;*self=next;Ok(())
    }
    /// Live field capture projects motivation through reload, and campaign AI
    /// abilities through this Context. Existing virtual fixtures additionally
    /// retain both as legacy roster metadata; do not inject it into native data.
    pub(crate) fn install_prepared(&self,rosters:&mut[Capture],sides:[u8;2],half:u8,legacy_metadata:bool)->Result<()> {
        if rosters.len()!=2 || !matches!(sides,[0,1]|[1,0]) || ![1,2].contains(&half)
            || self.boundaries.len()!=half as usize || !self.account.processed[half as usize-1]
            || self.boundaries.last().is_none_or(|b|b.half!=half || !b.effects.is_empty()) {
            return Err("Invalid prepared manager installation boundary".into());
        }
        let mut squads=rosters.to_vec();
        let next=self;
        let choices=[next.account.selected[half as usize-1],choice(&next.ai_team)?];
        for side in 0..2 {
            install(&mut squads[side],choices[sides[side] as usize],legacy_metadata)?;
            if sides[side]==1 && legacy_metadata {
                squads[side].team_fields.retain(|(k,_)|k!="ai_motivation");
                if let Some(profile)=next.ai_team.member("ai_motivation") {
                    squads[side].team_fields.push(("ai_motivation".into(),profile.clone()));
                }
            }
        }
        for (target,source) in rosters.iter_mut().zip(squads) {*target=source;}
        Ok(())
    }
    /// Apply in native physical team0/team1 order after loads and arrangements.
    pub fn apply_prepared(&mut self,scene:&mut crate::play_calculator::Scene,c:&mut crate::discipline::Captured,
        sides:[u8;2],half:u8)->Result<()> {
        if ![1,2].contains(&half) || !matches!(sides,[0,1]|[1,0]) {return Err("Invalid manager effect boundary".into());}
        let mut next=self.clone();let mut board=scene.clone();let mut context=c.clone();
        let boundary=next.boundaries.last_mut().ok_or("Missing prepared manager boundary")?;
        if boundary.half!=half || !boundary.effects.is_empty() {return Err("Manager effects already applied or out of order".into());}
        let choices=[next.account.selected[half as usize-1],choice(&next.ai_team)?];
        for side in 0..2 {
            boundary.effects.push(motivation_effects::apply(&mut board,&mut context,side,choices[sides[side] as usize])?);
            if next.native_field_projection {
                context.restarts[side].roster.as_mut().ok_or("Missing native manager field roster")?
                    .team_fields.retain(|(k,_)|k!="motivation" && k!="ai_motivation");
            }
        }
        *self=next;*scene=board;*c=context;Ok(())
    }
    pub fn validate_checkpoint(&self,period:u8)->Result<()> {
        self.account.validate()?;
        if let Some(m)=self.captured_kickoff {
            if self.account.selected[0].is_none_or(|s|s.id!=m.id || s.level!=m.level)
                || self.boundaries.first().is_none_or(|b|!b.payment.already_paid || b.payment.kind!=Some(m.id) || b.payment.cost!=0.) {
                return Err("Captured paid kickoff was replaced or charged again".into());
            }
        }else if self.boundaries.first().is_some_and(|b|b.payment.already_paid) {
            return Err("Missing captured paid kickoff provenance".into());
        }
        if self.boundaries.iter().skip(1).any(|b|b.payment.already_paid) {
            return Err("Only the captured kickoff is already paid".into());
        }
        if let Some(cup)=&self.cup {
            if self.league.is_some() || crate::cup_fixture::family(&self.account.competition)?!=cup.family
                || cup.lost_first_half {return Err("Inconsistent cup manager checkpoint".into());}
            rules::cup_chances(cup)?;
        }
        if ![1,2].contains(&period) || self.account.processed!=[true,period==2]
            || self.boundaries.len()!=period as usize || self.boundaries.iter().enumerate().any(|(i,b)|
            b.half as usize!=i+1 || b.effects.len()!=2 || !self.account.processed[i]) {
            return Err("Incomplete or inconsistent manager checkpoint".into());
        }
        Ok(())
    }
}
