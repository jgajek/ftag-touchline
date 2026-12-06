//! Source-ordered campaign startup prefix. Stop at the first unresolved
//! callback rather than presenting a later, shifted generator as kickoff RNG.
use crate::{draw_forecast::Generator,format::Result,manager_motivation::{self,AiFacts},
    roster::{Capture,Value},startup_repairs,startup_weather};
use serde::Serialize;

pub struct Input<'a> {
    pub weather:&'a startup_weather::Input,
    pub stored_weather:Option<&'a str>,
    /// Physical home/away index, never the normalized advisor club index.
    pub human_side:usize,
    pub human_roster:&'a Capture,
    pub ai_team:&'a Value,
    pub ai_facts:AiFacts,
    pub main_size:usize,
    pub notes:Option<&'a crate::startup_notes::Captured>,
}
#[derive(Debug,PartialEq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Boundary {GeneratedPlayer,RepairNotes,SetMatch,CheckSlice,SliceTimer,SliceYield,SetupCampaign,NetworkHandler,BackupData,RetailDump}
#[derive(Serialize)]
pub struct Stage {pub name:String,pub physical_side:Option<usize>,pub raw:Vec<u32>}
#[derive(Serialize)]
pub struct Replay {
    pub global:Generator,pub stages:Vec<Stage>,pub boundary:Boundary,
    pub boundary_side:Option<usize>,pub weather:String,pub generated_weather:String,
    pub season:Option<String>,
    /// None means the callback has not run, rather than no motivation chosen.
    pub selected_ai_team:Option<Value>,
    /// teamRepairs2 output only; recovery/backup follow the notes callback.
    pub repairs:startup_repairs::Replay,
    pub recovered_roster:Option<Capture>,
}

/// Advance the ordinary campaign handoff only. The optional slice state must
/// describe the invocation at playNextMatch.checkSlice, not a planning screen's
/// earlier instruction counters. Missing state stays an explicit boundary.
pub fn handoff(mut prefix:Replay,slice:Option<&crate::startup_slice::Input>)->Result<Handoff> {
    if prefix.boundary!=Boundary::SetMatch {return Err("Campaign handoff requires completed squad preparation".into());}
    for name in ["globals.set_match","ui.init.set_back","draft.matchSkip=0"] {
        prefix.stages.push(Stage{name:name.into(),physical_side:None,raw:vec![]});
    }
    let scheduling=slice.map(crate::startup_slice::replay).transpose()?;
    prefix.boundary=match scheduling.as_ref().map(|r|r.outcome) {
        None=>Boundary::CheckSlice,
        Some(crate::startup_slice::Outcome::TimerRequired)=>Boundary::SliceTimer,
        Some(crate::startup_slice::Outcome::YieldRequired)=>Boundary::SliceYield,
        Some(crate::startup_slice::Outcome::Continue)=>Boundary::SetupCampaign,
    };
    if scheduling.is_some() {prefix.stages.push(Stage{name:"checkSlice".into(),physical_side:None,raw:vec![]});}
    Ok(Handoff{prefix,scheduling})
}
#[derive(Serialize)]
pub struct Handoff {pub prefix:Replay,pub scheduling:Option<crate::startup_slice::Replay>}
#[derive(Serialize)]
pub struct TacticalSeed {pub handoff:Handoff,pub action_seed:Option<crate::startup_rng::ActionSeed>}
#[derive(Serialize)]
pub struct BackedUp {pub seeded:TacticalSeed,pub teams:[crate::startup_backup::Replay;2]}
/// Physical home/away rosters, after repair and manager selection. Stop before
/// save_dump: native SaveRetailDump submits a host command and suspends the VM.
/// No trace file or host command is produced by this portable replay.
pub fn backup(mut seeded:TacticalSeed,rosters:&[Capture;2])->Result<BackedUp> {
    if seeded.handoff.prefix.boundary!=Boundary::BackupData || seeded.action_seed.is_none() {
        return Err("Roster backup requires completed tactical seeding".into());
    }
    let teams=[crate::startup_backup::replay(&rosters[0])?,crate::startup_backup::replay(&rosters[1])?];
    seeded.handoff.prefix.stages.push(Stage{name:"copy_tactic_data".into(),physical_side:Some(0),raw:vec![]});
    seeded.handoff.prefix.stages.push(Stage{name:"copy_tactic_data".into(),physical_side:Some(1),raw:vec![]});
    seeded.handoff.prefix.stages.push(Stage{name:"trace_matchInfo".into(),physical_side:None,raw:vec![]});
    seeded.handoff.prefix.boundary=Boundary::RetailDump;
    Ok(BackedUp{seeded,teams})
}
/// RNG projection of ordinary setup_campaign metadata, followed by setup_rgen.
/// This does not replace metadata/field initialization in a match State.
/// The source-closed 18-function metadata graph contains no RNG draws. Host
/// network cleanup needs its separate captured-state guard before seeding.
pub fn seed_action(mut handoff:Handoff,network:Option<&crate::startup_network::Captured>)->Result<TacticalSeed> {
    if handoff.prefix.boundary!=Boundary::SetupCampaign
        || !handoff.scheduling.as_ref().is_some_and(|s|s.outcome==crate::startup_slice::Outcome::Continue) {
        return Err("Tactical startup seeding requires a verified non-yielding campaign handoff".into());
    }
    handoff.prefix.stages.push(Stage{name:"setup_campaign.metadata".into(),physical_side:None,raw:vec![]});
    handoff.prefix.boundary=Boundary::NetworkHandler;
    if !network.map(|n|n.registration_without_teardown()).transpose()?.unwrap_or(false) {
        return Ok(TacticalSeed{handoff,action_seed:None});
    }
    handoff.prefix.stages.push(Stage{name:"setNetworkHandler".into(),physical_side:None,raw:vec![]});
    // Supported prefix is non-broadcast: no override or reseeding is invented.
    let seed=crate::startup_rng::action_seed(&handoff.prefix.global,None)?;
    handoff.prefix.global=seed.global.clone();
    handoff.prefix.stages.push(Stage{name:"setup_rgen".into(),physical_side:None,raw:seed.raw.clone()});
    handoff.prefix.boundary=Boundary::BackupData;
    Ok(TacticalSeed{handoff,action_seed:Some(seed)})
}
pub fn replay(input:&Input<'_>,global:&Generator)->Result<Replay> {
    if input.human_side>1 || input.ai_facts.half!=1 || input.ai_facts.debug_mode {
        return Err("Campaign startup prefix requires ordinary kickoff and one human side".into());
    }
    let weather=startup_weather::replay(input.weather,global)?;
    let mut global=weather.generator;
    let mut stages=vec![Stage{name:"setup_matchInfo.weather".into(),physical_side:None,raw:weather.raw}];
    let mut selected_ai_team=None;
    // playNextMatch processes scheduled team_id.a before team_id.b. A home
    // human's unresolved notes callback therefore precedes away AI selection.
    if input.human_side==1 {
        let ai=manager_motivation::select_ai(input.ai_team,input.ai_facts,&global)?;
        global=ai.generator;selected_ai_team=Some(ai.team);
        stages.push(Stage{name:"apply_ai_motivation".into(),physical_side:Some(0),raw:ai.raw});
    }
    let repairs=startup_repairs::replay(input.human_roster,input.main_size)?;
    let mut boundary=if repairs.complete {Boundary::RepairNotes}else{Boundary::GeneratedPlayer};
    let mut boundary_side=Some(input.human_side);let mut recovered_roster=None;
    stages.push(Stage{name:"teamRepairs2".into(),physical_side:Some(input.human_side),raw:vec![]});
    if repairs.complete && input.notes.map(|n|n.existing_repairs_without_messages()).transpose()?.unwrap_or(false) {
        stages.push(Stage{name:"teamRepairs2_msg".into(),physical_side:Some(input.human_side),raw:vec![]});
        let mut next=repairs.roster.as_ref().ok_or("Missing completed startup repairs")?.clone();
        startup_repairs::recover_existing(&mut next)?;
        for name in ["force_recover_placement","backup_formation_half"] {
            stages.push(Stage{name:name.into(),physical_side:Some(input.human_side),raw:vec![]});
        }
        recovered_roster=Some(next);
        if input.human_side==0 {
            let ai=manager_motivation::select_ai(input.ai_team,input.ai_facts,&global)?;
            global=ai.generator;selected_ai_team=Some(ai.team);
            stages.push(Stage{name:"apply_ai_motivation".into(),physical_side:Some(1),raw:ai.raw});
        }
        boundary=Boundary::SetMatch;boundary_side=None;
    }
    Ok(Replay{global,stages,boundary,boundary_side,recovered_roster,
        weather:input.stored_weather.unwrap_or(&weather.generated_weather).into(),
        generated_weather:weather.generated_weather,season:weather.season,selected_ai_team,repairs})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn roster()->Capture {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut roster=state.contact_context.restarts[0].roster.clone().unwrap();
        roster.match_id=Some("amateur".into());
        for p in &mut roster.players {p.delete("card").unwrap();p.delete("trauma").unwrap();p.delete("trauma_recover").unwrap();}
        roster
    }
    fn weather()->startup_weather::Input {startup_weather::Input {country:"poland".into(),month:7,
        team:Value::Object(vec![]),modification:None,finals_override:false,default_only:false}}
    fn ai()->Value {Value::Object(vec![("ai_motivation".into(),Value::Object(vec![
        ("yell".into(),Value::Number(1.)),("inspire".into(),Value::Number(2.))]))])}
    #[test]
    fn physical_order_stops_home_human_before_away_ai_but_selects_home_ai_first() {
        let w=weather();let r=roster();let ai=ai();let before=serde_json::to_vec(&r).unwrap();
        let facts=AiFacts{eligible:true,debug_mode:false,half:1,chances:manager_motivation::Chances{ordinary:1.,important:0.}};
        for seed in [1,2,77,65535,u32::MAX] {
          for advance in [0,623,624] {
            let mut g=Generator::from_native_seed(seed);for _ in 0..advance {g.next();}
            let original=g.clone();let weather=startup_weather::replay(&w,&g).unwrap();
            for side in 0..2 {
                let out=replay(&Input{weather:&w,stored_weather:Some("snow"),human_side:side,human_roster:&r,
                    ai_team:&ai,ai_facts:facts,main_size:11,notes:None},&g).unwrap();
                assert_eq!(out.boundary,Boundary::RepairNotes);assert_eq!(out.boundary_side,Some(side));
                assert_eq!(out.weather,"snow");assert_eq!(out.season,weather.season);
                if side==0 {assert_eq!(out.global,weather.generator);assert!(out.selected_ai_team.is_none());assert_eq!(out.stages.len(),2);}
                else {
                    let expected=manager_motivation::select_ai(&ai,facts,&weather.generator).unwrap();
                    assert_eq!(out.global,expected.generator);assert_eq!(out.stages[1].raw,expected.raw);
                    assert_eq!(out.selected_ai_team,Some(expected.team));assert_eq!(out.stages.len(),3);
                }
            }
            assert_eq!(g,original);
          }
        }
        assert_eq!(serde_json::to_vec(&r).unwrap(),before);
    }
    #[test]
    fn generation_stops_before_notes_recovery_or_action_seeding() {
        let w=weather();let mut r=roster();let ai=ai();
        for p in &mut r.players {p.put("trauma_recover",Value::Number(1.)).unwrap();p.put("trauma",Value::Number(1.)).unwrap();}
        let facts=AiFacts{eligible:false,debug_mode:false,half:1,chances:manager_motivation::Chances{ordinary:0.,important:0.}};
        let out=replay(&Input{weather:&w,stored_weather:None,human_side:0,human_roster:&r,ai_team:&ai,
            ai_facts:facts,main_size:11,notes:None},&Generator::from_native_seed(2)).unwrap();
        assert_eq!(out.boundary,Boundary::GeneratedPlayer);assert!(out.repairs.roster.is_none());
        assert_eq!(out.weather,out.generated_weather);assert!(out.selected_ai_team.is_none());
    }
    #[test]
    fn halftime_and_debug_routes_are_not_silently_treated_as_kickoff() {
        let w=weather();let r=roster();let ai=ai();
        for (human_side,half,debug_mode) in [(2,1,false),(0,2,false),(0,1,true)] {
            let facts=AiFacts{eligible:false,debug_mode,half,chances:manager_motivation::Chances{ordinary:0.,important:0.}};
            assert!(replay(&Input{weather:&w,stored_weather:None,human_side,human_roster:&r,ai_team:&ai,
                ai_facts:facts,main_size:11,notes:None},&Generator::from_native_seed(1)).is_err());
        }
    }
    #[test]
    fn captured_empty_notes_allow_recovery_backup_and_both_ai_orientations() {
        let w=weather();let mut r=roster();r.limited_formation=Some(true);let ai=ai();
        let notes=crate::startup_notes::Captured{is_single:true,pending_trauma:0,pending_card:0};
        let facts=AiFacts{eligible:true,debug_mode:false,half:1,chances:manager_motivation::Chances{ordinary:1.,important:0.}};
        let before=serde_json::to_vec(&r).unwrap();
        for seed in [1,2,77,65535,u32::MAX] {for advance in [0,623,624] {for side in 0..2 {
            let mut g=Generator::from_native_seed(seed);for _ in 0..advance {g.next();}
            let weather=startup_weather::replay(&w,&g).unwrap();
            let expected_ai=manager_motivation::select_ai(&ai,facts,&weather.generator).unwrap();
            let expected_roster=startup_repairs::prepare_existing(&r,11).unwrap().roster.unwrap();
            let out=replay(&Input{weather:&w,stored_weather:Some("snow"),human_side:side,human_roster:&r,
                ai_team:&ai,ai_facts:facts,main_size:11,notes:Some(&notes)},&g).unwrap();
            assert_eq!(out.boundary,Boundary::SetMatch);assert_eq!(out.boundary_side,None);
            assert_eq!(out.global,expected_ai.generator);assert_eq!(out.selected_ai_team,Some(expected_ai.team));
            assert_eq!(serde_json::to_vec(&out.recovered_roster).unwrap(),serde_json::to_vec(&Some(expected_roster)).unwrap());
            assert_eq!(out.stages.iter().filter(|s|s.name=="apply_ai_motivation").count(),1);
            assert_eq!(out.stages.len(),6);
        }}}
        assert_eq!(serde_json::to_vec(&r).unwrap(),before);
    }
    #[test]
    fn pending_notes_or_generation_cannot_cross_the_callback_boundary() {
        let w=weather();let mut r=roster();r.limited_formation=Some(true);let ai=ai();
        let facts=AiFacts{eligible:true,debug_mode:false,half:1,chances:manager_motivation::Chances{ordinary:1.,important:0.}};
        for (trauma,card) in [(1,0),(0,1),(2,2)] {for side in 0..2 {
            let notes=crate::startup_notes::Captured{is_single:true,pending_trauma:trauma,pending_card:card};
            let out=replay(&Input{weather:&w,stored_weather:None,human_side:side,human_roster:&r,
                ai_team:&ai,ai_facts:facts,main_size:11,notes:Some(&notes)},&Generator::from_native_seed(2)).unwrap();
            assert_eq!(out.boundary,Boundary::RepairNotes);assert!(out.recovered_roster.is_none());
            assert_eq!(out.selected_ai_team.is_some(),side==1);
        }}
        for p in &mut r.players {p.put("trauma_recover",Value::Number(1.)).unwrap();p.put("trauma",Value::Number(1.)).unwrap();}
        let notes=crate::startup_notes::Captured{is_single:true,pending_trauma:0,pending_card:0};
        let out=replay(&Input{weather:&w,stored_weather:None,human_side:0,human_roster:&r,
            ai_team:&ai,ai_facts:facts,main_size:11,notes:Some(&notes)},&Generator::from_native_seed(2)).unwrap();
        assert_eq!(out.boundary,Boundary::GeneratedPlayer);assert!(out.recovered_roster.is_none());
    }
    #[test]
    fn handoff_never_advances_rng_or_crosses_unknown_timing_and_yield_boundaries() {
        let w=weather();let mut r=roster();r.limited_formation=Some(true);let ai=ai();
        let notes=crate::startup_notes::Captured{is_single:true,pending_trauma:0,pending_card:0};
        let facts=AiFacts{eligible:false,debug_mode:false,half:1,chances:manager_motivation::Chances{ordinary:0.,important:0.}};
        let input=Input{weather:&w,stored_weather:None,human_side:0,human_roster:&r,ai_team:&ai,
            ai_facts:facts,main_size:11,notes:Some(&notes)};
        let g=Generator::from_native_seed(2);
        let prefix=replay(&input,&g).unwrap();let expected=prefix.global.clone();
        let missing=handoff(prefix,None).unwrap();assert_eq!(missing.prefix.boundary,Boundary::CheckSlice);
        assert_eq!(missing.prefix.global,expected);assert!(handoff(missing.prefix,None).is_err());
        let absent=crate::startup_slice::Input{instructions:100,budget:None};
        let pending=crate::startup_slice::Input{instructions:1025,budget:Some(crate::startup_slice::Budget {
            disabled:false,accumulated:0,nesting:0,deadline:0.5,elapsed:None,
        })};
        let mut yielded=pending.clone();yielded.budget.as_mut().unwrap().elapsed=Some(0.5);
        for (slice,boundary) in [(&absent,Boundary::SetupCampaign),(&pending,Boundary::SliceTimer),(&yielded,Boundary::SliceYield)] {
            let out=handoff(replay(&input,&g).unwrap(),Some(slice)).unwrap();
            assert_eq!(out.prefix.boundary,boundary);assert_eq!(out.prefix.global,expected);
            assert_eq!(out.prefix.stages.last().unwrap().name,"checkSlice");
        }
        let unresolved=replay(&Input{notes:None,..input},&g).unwrap();assert!(handoff(unresolved,Some(&absent)).is_err());
    }
    #[test]
    fn tactical_seed_follows_weather_and_ai_and_requires_safe_network_cleanup() {
        let w=weather();let mut r=roster();r.limited_formation=Some(true);let ai=ai();
        let notes=crate::startup_notes::Captured{is_single:true,pending_trauma:0,pending_card:0};
        let facts=AiFacts{eligible:true,debug_mode:false,half:1,chances:manager_motivation::Chances{ordinary:1.,important:0.}};
        let slice=crate::startup_slice::Input{instructions:20,budget:None};
        let safe=crate::startup_network::Captured{direct_mode_vtable:true,peers_present:[false,false],old_handler_references:Some(2),peers:[None,None]};
        let mut unsafe_refs=safe.clone();unsafe_refs.old_handler_references=Some(1);
        let mut peer=safe.clone();peer.peers_present[1]=true;
        for seed in [1,2,77,65535,u32::MAX] {for advance in [0,623,624] {for side in 0..2 {
            let mut g=Generator::from_native_seed(seed);for _ in 0..advance {g.next();}
            let input=Input{weather:&w,stored_weather:None,human_side:side,human_roster:&r,ai_team:&ai,
                ai_facts:facts,main_size:11,notes:Some(&notes)};
            let expected_weather=startup_weather::replay(&w,&g).unwrap();
            let expected_ai=manager_motivation::select_ai(&ai,facts,&expected_weather.generator).unwrap();
            let expected=crate::startup_rng::action_seed(&expected_ai.generator,None).unwrap();
            let result=seed_action(handoff(replay(&input,&g).unwrap(),Some(&slice)).unwrap(),Some(&safe)).unwrap();
            assert_eq!(result.handoff.prefix.boundary,Boundary::BackupData);
            assert_eq!(result.handoff.prefix.global,expected.global);
            assert_eq!(serde_json::to_value(result.action_seed.unwrap()).unwrap(),serde_json::to_value(expected).unwrap());
            let mut inactive=safe.clone();inactive.peers_present[0]=true;
            inactive.peers[0]=Some(crate::startup_network::Peer{flags:0,task_count:0,entry_count:0,lobby_present:false,script_handles:[false,false]});
            let with_peer=seed_action(handoff(replay(&input,&g).unwrap(),Some(&slice)).unwrap(),Some(&inactive)).unwrap();
            assert_eq!(with_peer.handoff.prefix.boundary,Boundary::BackupData);
            assert_eq!(serde_json::to_value(with_peer.action_seed.unwrap()).unwrap(),
                serde_json::to_value(crate::startup_rng::action_seed(&expected_ai.generator,None).unwrap()).unwrap());
            let seeded=seed_action(handoff(replay(&input,&g).unwrap(),Some(&slice)).unwrap(),Some(&inactive)).unwrap();
            let primary=seeded.action_seed.as_ref().unwrap().primary.clone();
            let entry=seeded.handoff.prefix.global.clone();
            let backed=backup(seeded,&[r.clone(),r.clone()]).unwrap();
            assert_eq!(backed.seeded.handoff.prefix.global,entry);
            assert_eq!(backed.seeded.handoff.prefix.boundary,Boundary::RetailDump);
            assert_eq!(backed.seeded.action_seed.as_ref().unwrap().primary,primary);
            for network in [None,Some(&unsafe_refs),Some(&peer)] {
                let blocked=seed_action(handoff(replay(&input,&g).unwrap(),Some(&slice)).unwrap(),network).unwrap();
                assert_eq!(blocked.handoff.prefix.boundary,Boundary::NetworkHandler);assert!(blocked.action_seed.is_none());
                assert_eq!(blocked.handoff.prefix.global,expected_ai.generator);
            }
            let unknown=handoff(replay(&input,&g).unwrap(),None).unwrap();assert!(seed_action(unknown,Some(&safe)).is_err());
        }}}
    }
}
