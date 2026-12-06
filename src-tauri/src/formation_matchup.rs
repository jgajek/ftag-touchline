//! Cheap, deterministic opening analysis for formation proposal ordering.
//! Uses source-derived geometry/skill rules, not completed-game scores.
//! Native opening ratings are heuristic units, never win probabilities.
use crate::{format::Result,roster::{Capture,Value},simulation::State,simulation_search};
use serde::Serialize;

#[derive(Clone,Debug,Serialize)]
pub struct Opening {pub route:String,pub rating:f32,pub players:Vec<String>}
#[derive(Clone,Debug,Serialize)]
pub struct Footballer {
    pub manage_id:usize,pub name:String,pub class:String,pub placement:[f32;2],
    pub talent:Option<f32>,pub skills:Vec<(String,f32)>,
}
#[derive(Clone,Debug,Serialize)]
pub struct TacticalReason {
    pub objective:String,pub route:String,pub players:Vec<String>,pub advice:String,
}
#[derive(Clone,Debug,Serialize)]
pub struct KickoffPossession {
    pub ours:bool,pub manage_id:usize,pub name:String,pub class:String,
}
#[derive(Clone,Debug,Serialize)]
pub struct Assessment {
    #[serde(skip_serializing_if="Option::is_none")]
    pub kickoff_possession:Option<KickoffPossession>,
    pub shape:[usize;4],pub opponent_shape:[usize;4],
    pub attacking_openings:Vec<Opening>,pub opponent_openings:Vec<Opening>,
    pub opponent_players:Vec<Footballer>,
    pub ordinary_shots:Vec<crate::movement::PrecisionRoute>,
    pub opponent_ordinary_shots:Vec<crate::movement::PrecisionRoute>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub ordinary_power_shots:Vec<crate::movement::PowerRoute>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub opponent_ordinary_power_shots:Vec<crate::movement::PowerRoute>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub finishing_skills:Vec<crate::movement::FinishingSkillMatchup>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub opponent_finishing_skills:Vec<crate::movement::FinishingSkillMatchup>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub finishing_skill_issues:Vec<String>,
    pub reasoning:Vec<TacticalReason>,
}
// These are conditional formation hypotheses. Native opening eligibility and
// participant selection supply the evidence; no talent totals or invented odds.
fn route_advice(route:&str,defending:bool)->Option<&'static str> {
    Some(if defending {match route {
        "far_pass"=>"Disrupt the delivery-to-finisher connection. Compare the receiving forward's finishing skill with the goalkeeper's matching counter before committing another defender.",
        r if r.starts_with("head_play")=>"Defend the delivery and the aerial receiver as a pair. Denying foot possession or access to crossing range can stop the route before the header. Compare aerial defenders and goalkeeper Playing Out; an ordinary shot screen alone does not establish protection against a header.",
        r if r.starts_with("cannon_kick")=>"Break the layoff-to-Cannon Shot combination. Check both the delivery square and the goalkeeper's Strong Goalkeeper counter rather than stacking ordinary shot blockers.",
        r if r.starts_with("kick_forward")=>"Cover the Nutmeg combination's receiving and advance squares. Preserve a second line of defence when moving a defender toward the delivery player.",
        r if r.starts_with("flank_run")=>"Keep coverage on this winger's flank and retain cover behind the first defender. Central defensive numbers alone do not answer the wing route.",
        _=>return None,
    }}else{match route {
        "far_pass"=>"Keep the long-pass provider connected to the finishing forward. Preserve a usable receiving square and compare the finisher's skill against the goalkeeper's counter.",
        r if r.starts_with("head_play")=>"Keep the crossing provider and aerial finisher available together. The provider needs foot possession in crossing range with enough actions left; setup alignment alone does not make a cross executable. Compare aerial coverage and goalkeeper Playing Out before sacrificing midfield delivery.",
        r if r.starts_with("cannon_kick")=>"Preserve the layoff provider and Cannon Shot finisher together. A stronger isolated shooter is not a replacement for the complete combination.",
        r if r.starts_with("kick_forward")=>"Preserve the provider-to-Nutmeg-forward combination and room to advance. Compare the opponent's coverage of the receiving side.",
        r if r.starts_with("flank_run")=>"Use this winger's flank as an attacking route while retaining a path to supply the winger. Do not remove the delivery support merely to add a forward.",
        _=>return None,
    }})
}
fn reasoning(own:&[Opening],opponent:&[Opening])->Vec<TacticalReason> {
    let mut out=vec![];
    for (items,defending) in [(opponent,true),(own,false)] {
        for o in items {
            if let Some(advice)=route_advice(&o.route,defending) {
                out.push(TacticalReason{objective:if defending {"Defend"}else{"Exploit"}.into(),
                    route:o.route.clone(),players:o.players.clone(),advice:advice.into()});
            }
        }
    }
    out
}
fn field_players(r:&Capture)->Result<Vec<(usize,Value)>> {
    let mut out=vec![];
    for (id,p) in r.players.iter().enumerate() {
        let active=if r.active.is_empty() {
            p.placement()?[1]>=0. && !r.disabled.iter().any(|d|d.manage_id as usize==id)
        }else{r.active.iter().any(|a|a.manage_id as usize==id)};
        if active {out.push((id,p.clone()));}
    }
    Ok(out)
}
fn shape(players:&[(usize,Value)])->Result<[usize;4]> {
    let mut out=[0;4];
    for (_,p) in players {out[crate::formation_placement::position(p.placement()?,0.)?.role]+=1;}
    Ok(out)
}
fn opening_members(team:&[Value],opponent:&[Value],match_id:&str)->Result<Vec<(String,f32,Vec<usize>)>> {
    let partial=crate::formation_threat::partial(team,opponent,&[],match_id)?;
    let eligible=partial.eligible.iter().map(|&id|team[id].clone()).collect::<Vec<_>>();
    let mut out=vec![];
    for (route,rating) in partial.scores {
        if rating<=0. {continue;}
        use crate::formation_participants::Kind;
        let right=route.ends_with("_r");
        let kind=match route.as_str() {
            "far_pass"=>Kind::FarPass,
            "flank_run_l"|"flank_run_r"=>Kind::Flank{right},
            "head_play_l"|"head_play_r"|"head_play_super_l"|"head_play_super_r"=>Kind::Head{right,skip_midfielder:false},
            "head_play_ext_l"|"head_play_ext_r"=>Kind::HeadExtended,
            "cannon_kick_l"|"cannon_kick_r"=>Kind::Cannon{right},
            "kick_forward_l"|"kick_forward_r"=>Kind::KickForward{right},
            _=>continue,
        };
        let participants=crate::formation_participants::select(&eligible,kind,&partial.goalkeeper)?;
        if participants.is_empty() {continue;}
        let players=participants.iter().map(|p|partial.eligible[p.player]).collect();
        out.push((route,rating,players));
    }
    out.sort_by(|a,b|b.1.total_cmp(&a.1));
    Ok(out)
}
fn openings(team:&[Value],opponent:&[Value],match_id:&str)->Result<Vec<Opening>> {
    opening_members(team,opponent,match_id)?.into_iter().map(|(route,rating,members)| {
        let players=members.into_iter().map(|i|team[i].required("name").map(|v|v.text().unwrap_or("Player").to_string())).collect::<Result<Vec<_>>>()?;
        Ok(Opening{route,rating,players})
    }).collect()
}
/// Stable campaign identities of the native opening providers and finishers.
/// Names are presentation only; duplicate names never identify a participant.
pub(crate) fn attacking_participants(state:&State)->Result<std::collections::BTreeSet<usize>> {
    let side=simulation_search::human_side(state)?;
    let own=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing attacking roster")?;
    let other=state.contact_context.restarts[1-side].roster.as_ref().ok_or("Missing defending roster")?;
    let human=field_players(own)?;let opponent=field_players(other)?;
    let a=human.iter().map(|(_,p)|p.clone()).collect::<Vec<_>>();
    let b=opponent.into_iter().map(|(_,p)|p).collect::<Vec<_>>();
    Ok(opening_members(&a,&b,own.match_id.as_deref().unwrap_or(""))?.into_iter()
        .flat_map(|(_,_,members)|members.into_iter().map(|i|human[i].0).collect::<Vec<_>>()).collect())
}
pub fn assess(state:&State)->Result<Assessment> {
    let side=simulation_search::human_side(state)?;
    let own=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing matchup squad")?;
    let other=state.contact_context.restarts[1-side].roster.as_ref().ok_or("Missing matchup opponent")?;
    let human=field_players(own)?;let opponent=field_players(other)?;
    let a=human.iter().map(|(_,p)|p.clone()).collect::<Vec<_>>();
    let b=opponent.iter().map(|(_,p)|p.clone()).collect::<Vec<_>>();
    let mut opponent_players=vec![];
    for (manage_id,p) in &opponent {
        opponent_players.push(Footballer{manage_id:*manage_id,
            name:p.required("name")?.text().unwrap_or("Player").into(),
            class:crate::formation_analysis::class_name(p)?,placement:p.placement()?,
            talent:p.member("genius").map(Value::number).transpose()?,
            skills:crate::formation_analysis::skills(p,true)?.0});
    }
    let attacking_openings=openings(&a,&b,own.match_id.as_deref().unwrap_or(""))?;
    let opponent_openings=openings(&b,&a,other.match_id.as_deref().unwrap_or(""))?;
    let reasoning=reasoning(&attacking_openings,&opponent_openings);
    Ok(Assessment{kickoff_possession:None,shape:shape(&human)?,opponent_shape:shape(&opponent)?,
        attacking_openings,opponent_openings,opponent_players,reasoning,
        ordinary_shots:crate::movement::precision_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?,
        opponent_ordinary_shots:crate::movement::precision_routes(&state.scene,&state.contact_context,&state.draw_snapshot,(1-side) as u8)?,
        ordinary_power_shots:crate::movement::power_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?,
        opponent_ordinary_power_shots:crate::movement::power_routes(&state.scene,&state.contact_context,&state.draw_snapshot,(1-side) as u8)?,
        finishing_skills:vec![],opponent_finishing_skills:vec![],finishing_skill_issues:vec![]})
}
/// Selected-plan explanations only. Proposal ordering does not pay for these
/// conditional skill inspections and does not treat their ranges as utility.
pub fn assess_for_advice(state:&State)->Result<Assessment> {
    let mut out=assess(state)?;let side=simulation_search::human_side(state)?;
    out.kickoff_possession=kickoff_possession(state,side);
    // Only selected-plan presentation pays for this small geometric network.
    // It neither forecasts actions nor changes proposal ordering or match utility.
    if let Ok(network)=crate::formation_progression::analyse(state,&out.ordinary_shots) {
        if let Some(reason)=ordinary_delivery_reason(state,&out.ordinary_shots,&network,side) {out.reasoning.push(reason);}
    }
    for (team,own) in [(side,true),(1-side,false)] {
        match crate::movement::finishing_skill_matchups(&state.scene,&state.contact_context,&state.draw_snapshot,team as u8) {
            Ok(rows)=>if own {out.finishing_skills=rows}else{out.opponent_finishing_skills=rows},
            Err(error)=>out.finishing_skill_issues.push(format!("{} finishing skills: {error}",if own {"Our"}else{"Opponent"})),
        }
    }
    Ok(out)
}
fn ordinary_delivery_reason(state:&State,shots:&[crate::movement::PrecisionRoute],network:&crate::formation_progression::Network,side:usize)->Option<TacticalReason> {
    let roster=state.contact_context.restarts[side].roster.as_ref()?;
    let (shot,connection)=shots.iter().filter_map(|shot|{
        let id=roster.active.iter().find(|p|p.field_id==shot.actor)?.manage_id as usize;
        Some((shot,network.from_goalkeeper.iter().find(|p|p.manage_id==id)?))
    }).max_by(|(a,_),(b,_)|a.rolls[1].cmp(&b.rolls[1]).then_with(||b.actor.cmp(&a.actor)))?;
    let advice=match connection.minimum_passes {
        Some(hops)=>format!("The starting positions connect your goalkeeper to this finisher in at least {hops} ordinary ground {}. Keep a midfield link when advancing the forward: a stronger shooting square can require an extra pass. This does not guarantee delivery past the opponent or a scoring line.",if hops==1 {"pass"}else{"passes"}),
        None=>"The starting positions provide no chain of ordinary ground passes from your goalkeeper to this finisher. Compare a midfield link before advancing the forward. Carries, skills and later movement can create other routes.".into(),
    };
    Some(TacticalReason{objective:"Build".into(),route:"ordinary_finishing".into(),players:vec![shot.name.clone()],advice})
}
/// The actual deployed native owner, not the nominal scene selection or a
/// speculative first-kicker recalculation. Only untouched kickoff is described.
fn kickoff_possession(state:&State,human:usize)->Option<KickoffPossession> {
    let c=&state.contact_context;let clock=c.turn_state.as_ref()?;
    if c.game.duration!=0. || clock.period!=1 || clock.terminated
        || c.restarts.iter().any(|r|r.phase.is_some()) {return None;}
    let owners=c.restarts.iter().enumerate().filter(|(_,r)|(0..=10).contains(&r.ball_slot))
        .map(|(side,r)|(side,side as u32*100+r.ball_slot as u32+1)).collect::<Vec<_>>();
    let [(side,id)]=owners.as_slice() else{return None};
    let player=state.scene.players.iter().find(|p|p.id==*id && p.team as usize==*side && !p.wall)?;
    let roster=c.restarts[*side].roster.as_ref()?;
    let man=roster.active.iter().find(|m|m.field_id==*id)?;
    Some(KickoffPossession{ours:*side==human,manage_id:man.manage_id as usize,
        name:player.name.clone(),class:player.class.clone()})
}
impl Assessment {
    /// Minimax ordering over all recognised routes, strongest first. Equal
    /// primary threats must not hide a newly exposed secondary combination.
    /// This spends no match attempts; completed utility still selects the plan.
    /// Talent is reported, but is NOT converted to an invented rating bonus.
    pub(crate) fn compare(&self,other:&Self)->std::cmp::Ordering {
        fn risks(a:&[Opening],b:&[Opening])->std::cmp::Ordering {
            let mut a=a.iter().map(|o|o.rating).collect::<Vec<_>>();
            let mut b=b.iter().map(|o|o.rating).collect::<Vec<_>>();
            a.sort_by(|a,b|b.total_cmp(a));b.sort_by(|a,b|b.total_cmp(a));
            for i in 0..a.len().max(b.len()) {
                let order=a.get(i).unwrap_or(&0.).total_cmp(b.get(i).unwrap_or(&0.));
                if !order.is_eq() {return order;}
            }
            std::cmp::Ordering::Equal
        }
        risks(&self.opponent_openings,&other.opponent_openings)
            .then_with(||self.opponent_ordinary_shots.iter().filter(|s|s.can_beat_contest_floors).count()
                .cmp(&other.opponent_ordinary_shots.iter().filter(|s|s.can_beat_contest_floors).count()))
            .then_with(||risks(&other.attacking_openings,&self.attacking_openings))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kickoff_identity_uses_native_owner_and_rejects_ambiguous_or_late_states() {
        let mut s:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let human=simulation_search::human_side(&s).unwrap();
        let players=(0..2).map(|side|s.scene.players.iter().find(|p|p.team as usize==side && !p.wall).unwrap().clone()).collect::<Vec<_>>();
        for r in &mut s.contact_context.restarts {r.ball_slot=-1;}
        let selected=&players[human];s.scene.ball=players[1-human].id;
        s.contact_context.restarts[human].ball_slot=(selected.id%100-1) as i32;
        let before=crate::match_checkpoint::state_digest(&s).unwrap();
        let actual=kickoff_possession(&s,human).unwrap();
        assert!(actual.ours);assert_eq!(actual.name,selected.name);assert_eq!(actual.class,selected.class);
        assert_eq!(actual.manage_id,s.contact_context.restarts[human].roster.as_ref().unwrap().active.iter()
            .find(|p|p.field_id==selected.id).unwrap().manage_id as usize);
        assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
        s.contact_context.restarts[1-human].ball_slot=(players[1-human].id%100-1) as i32;
        assert!(kickoff_possession(&s,human).is_none(),"two owners cannot be described as kickoff possession");
        s.contact_context.restarts[human].ball_slot=-1;
        assert!(!kickoff_possession(&s,human).unwrap().ours);
        s.contact_context.game.duration=1.;assert!(kickoff_possession(&s,human).is_none());
        s.contact_context.game.duration=0.;
        s.scene.players.retain(|p|p.id!=players[1-human].id);
        assert!(kickoff_possession(&s,human).is_none());
    }
    #[test]
    fn assessment_uses_active_opponent_and_preserves_all_private_state() {
        let s:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let before=crate::match_checkpoint::state_digest(&s).unwrap();let report=assess(&s).unwrap();
        let side=simulation_search::human_side(&s).unwrap();let roster=s.contact_context.restarts[1-side].roster.as_ref().unwrap();
        assert_eq!(report.opponent_players.len(),roster.active.len());
        assert!(report.opponent_players.iter().all(|p|roster.active.iter().any(|a|a.manage_id as usize==p.manage_id)));
        assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
        let mut changed=s.clone();let r=changed.contact_context.restarts[1-side].roster.as_mut().unwrap();
        let bench=(0..r.players.len()).find(|id|!r.active.iter().any(|a|a.manage_id as usize==*id)).unwrap();
        r.players[bench].put("genius",Value::Number(999.)).unwrap();
        assert_eq!(serde_json::to_value(&report).unwrap(),serde_json::to_value(assess(&changed).unwrap()).unwrap());
    }
    #[test]
    fn tactical_order_uses_route_risk_then_opportunity_not_talent_totals() {
        let base=Assessment{kickoff_possession:None,shape:[1,4,3,3],opponent_shape:[1,4,4,2],attacking_openings:vec![],opponent_openings:vec![],opponent_players:vec![],ordinary_shots:vec![],opponent_ordinary_shots:vec![],ordinary_power_shots:vec![],opponent_ordinary_power_shots:vec![],finishing_skills:vec![],opponent_finishing_skills:vec![],finishing_skill_issues:vec![],reasoning:vec![]};
        let mut threat=base.clone();threat.opponent_openings=vec![Opening{route:"flank_run_l".into(),rating:45.,players:vec![]}];
        assert!(base.compare(&threat).is_lt());
        let mut attack=base.clone();attack.attacking_openings=vec![Opening{route:"cannon_kick_l".into(),rating:20.,players:vec![]}];
        assert!(attack.compare(&base).is_lt());assert!(base.compare(&base).is_eq());
    }
    #[test]
    fn delivery_without_a_matching_finisher_is_not_an_attacking_plan() {
        let midfield=Value::Object(vec![
            ("name".into(),Value::Text("Delivery only".into())),
            ("class".into(),Value::Number(2.)),("class_star".into(),Value::Number(2.)),
            ("placement".into(),Value::Vector(vec![3.,5.])),
            ("energy".into(),Value::Number(100.)),("param".into(),Value::Vector(vec![20.;4])),
            ("skill".into(),Value::Object(vec![("".into(),Value::Null),("".into(),Value::Null)])),
        ]);
        let team=vec![midfield];
        assert!(crate::formation_threat::partial(&team,&[],&[],"").unwrap().scores.iter().any(|(_,s)|*s>0.));
        assert!(openings(&team,&[],"").unwrap().is_empty());
    }
    #[test]
    fn equal_primary_threat_does_not_hide_an_exposed_secondary_route() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut safe=assess(&state).unwrap();
        safe.opponent_openings=vec![Opening{route:"far_pass".into(),rating:80.,players:vec!["Provider".into(),"Finisher".into()]}];
        let mut exposed=safe.clone();
        exposed.opponent_openings.push(Opening{route:"head_play_l".into(),rating:45.,players:vec!["Crosser".into(),"Header".into()]});
        assert!(safe.compare(&exposed).is_lt());
        exposed.opponent_openings.reverse();
        assert!(safe.compare(&exposed).is_lt(),"Route list order cannot change tactical priority");
        let reasons=reasoning(&safe.opponent_openings,&exposed.opponent_openings);
        assert!(reasons.iter().any(|r|r.objective=="Defend" && r.players==["Crosser","Header"] && r.advice.contains("Playing Out")));
        assert!(reasons.iter().any(|r|r.objective=="Exploit" && r.players==["Provider","Finisher"]));
        assert!(reasoning(&[],&[]).is_empty(),"No invented skill combination for a squad without an eligible route");
    }
    #[test]
    fn ordinary_delivery_explanation_is_selected_only_identity_bound_and_read_only() {
        for raw in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),include_str!("../../tests/fixtures/constructed-away-kickoff.json")] {
            let state:State=serde_json::from_str(raw).unwrap();let mut state=crate::preparation_advice::human_perspective(&state).unwrap();
            let before=crate::match_checkpoint::state_digest(&state).unwrap();
            let plain=assess(&state).unwrap();let advice=assess_for_advice(&state).unwrap();
            let ordinary=advice.reasoning.iter().filter(|r|r.route=="ordinary_finishing").collect::<Vec<_>>();assert_eq!(ordinary.len(),1);
            assert!(!plain.reasoning.iter().any(|r|r.route=="ordinary_finishing"));
            let shots=|m:&Assessment|serde_json::to_value((&m.ordinary_shots,&m.ordinary_power_shots,&m.opponent_ordinary_shots,&m.opponent_ordinary_power_shots,&m.attacking_openings,&m.opponent_openings)).unwrap();
            assert_eq!(shots(&plain),shots(&advice));assert!(plain.compare(&advice).is_eq());
            assert_eq!(before,crate::match_checkpoint::state_digest(&state).unwrap());
            let wording=ordinary[0].advice.clone();assert_eq!(ordinary[0].players.len(),1);
            for p in &mut state.scene.players {p.name="Same name".into();}
            let renamed=assess_for_advice(&state).unwrap();let renamed=renamed.reasoning.iter().find(|r|r.route=="ordinary_finishing").unwrap();
            assert_eq!(wording,renamed.advice);assert_eq!(renamed.players,vec!["Same name"]);
        }
    }
}
