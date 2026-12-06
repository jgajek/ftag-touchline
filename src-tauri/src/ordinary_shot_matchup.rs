//! Read-only ordinary-shot envelopes using the executor's own shot kernel.
//! Assumes possession at the current square; establishes no delivery/reach plan.
use super::*;
#[derive(Clone,Debug,Serialize)]
pub struct ShotBlocker {
    pub id:u32,pub name:String,pub giftedness:u8,pub potential:u32,
    pub rolls:[u32;2],pub intercept_at:[i32;2],pub moves:bool,
}
#[derive(Clone,Debug,Serialize)]
pub struct PrecisionRoute {
    pub actor:u32,pub name:String,pub origin:[i32;2],pub goal:[i32;2],
    pub giftedness:u8,pub potential:u32,pub rolls:[u32;2],
    pub blockers:Vec<ShotBlocker>,pub wall:Option<[i32;2]>,
    /// Conservative support envelope only. Balanced-history exclusions and
    /// coupled RNG consumption can make a nominally possible roll unavailable.
    pub can_beat_contest_floors:bool,
}
/// Same envelope fields as the legacy precision record; separate entry point
/// selects the power kernel. Neither envelope predicts a rebound continuation.
pub type PowerRoute=PrecisionRoute;
pub(super) fn support(potential:u32,gift:u8,snapshot:&Snapshot)->[u32;2] {
    let mode=match snapshot.low_random {1=>"reduced",3=>"reduced_plus",_=>"normal"};
    let (high,low)=crate::play_calculator::roll_range(potential,mode,gift);
    [low,high]
}
pub fn precision_routes(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot,team:u8)->Result<Vec<PrecisionRoute>> {
    routes(scene,context,snapshot,team,false)
}
pub fn power_routes(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot,team:u8)->Result<Vec<PowerRoute>> {
    routes(scene,context,snapshot,team,true)
}
fn routes(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot,team:u8,power:bool)->Result<Vec<PrecisionRoute>> {
    snapshot.validate()?;
    if team>1 || scene.players.iter().any(|p|p.team>1 || p.giftedness>5) {return Err("Invalid shooting matchup team or giftedness".into());}
    let mut run=inspection_run(scene,context,snapshot);run.last_touch=team;
    let goal=[if team==0 {11}else{0},3];let mut out=vec![];
    for (a,p) in scene.players.iter().enumerate() {
        if p.team!=team || p.wall || p.is_goalkeeper()
            || context.players.get(&p.id).is_some_and(|n|n.unavailable || n.injured || n.card==2) {continue;}
        let at=point(p);let distance=(at[0]-goal[0]).abs().max((at[1]-goal[1]).abs());
        if !(1..=4).contains(&distance) {continue;}
        let action=if power {"power"}else{"precision"};
        run.scene.actor=p.id;run.scene.ball=p.id;run.scene.action=action.into();
        run.scene.target=goal;run.ball=Some(p.id);run.ball_pos=at;
        let potential=run.ordinary_shot_potential(a,false,action)?;
        let chain=run.kick_chain(a,if power {ordinary_shots::power_parameters()}else{ordinary_shots::precision_parameters()},"kick");
        let rolls=support(potential,p.giftedness,snapshot);let mut blockers=vec![];
        for d in chain.defenders {
            if !d.direct && d.defence==0. {continue;}
            let player=&scene.players[d.man];
            let potential=crate::native_math::round(d.defence*100.).max(1.) as u32;
            blockers.push(ShotBlocker{id:player.id,name:player.name.clone(),giftedness:player.giftedness,
                potential,rolls:support(potential,player.giftedness,snapshot),intercept_at:d.tile,moves:d.moves});
        }
        let can_beat_contest_floors=chain.wall.is_none() && blockers.iter().all(|d|rolls[1]>=d.rolls[0]);
        out.push(PrecisionRoute{actor:p.id,name:p.name.clone(),origin:at,goal,giftedness:p.giftedness,
            potential,rolls,blockers,wall:chain.wall,can_beat_contest_floors});
    }
    debug_assert!(run.raw.is_empty() && run.campaign_raw.is_empty());
    Ok(out)
}
pub(super) fn inspection_run(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot)->Run {
    Run {
        plan_failed:false,logic_reset:false,attribute_cache:current_attributes(scene),
        stop_reaction:false,native_failed:false,skill_result:1,offside:false,goal:false,
        scored_by:None,pending_free_kick:None,pending_penalty:None,pending_changes:None,
        victim_link_id:None,changes:vec![],scene:scene.clone(),rng:snapshot.clone(),
        context:context.clone(),stages:vec![],raw:vec![],campaign_raw:vec![],energy:BTreeMap::new(),
        ball:Some(scene.ball),ball_pos:context.ball_position,last_touch:0,outcome:String::new(),success:true,
    }
}
/// Conditional ordinary-finishing repertoire at four equal distances, both
/// open play and a free kick. Current attributes/energy/classes are retained:
/// no relocation, future class bonus, legal delivery or restart is established.
#[derive(Clone,Debug,Serialize)]
pub struct FinishingReserve {pub actor:u32,pub name:String,pub support:[[u32;2];8]}
pub fn finishing_reserves(scene:&Scene,context:&discipline::Captured,snapshot:&Snapshot,team:u8)->Result<Vec<FinishingReserve>> {
    snapshot.validate()?;
    if team>1 || scene.players.iter().any(|p|p.team>1 || p.giftedness>5) {return Err("Invalid finishing reserve team or giftedness".into());}
    let mut run=inspection_run(scene,context,snapshot);run.last_touch=team;let mut out=vec![];
    for (a,p) in scene.players.iter().enumerate() {
        if p.team!=team || p.wall || p.is_goalkeeper()
            || context.players.get(&p.id).is_some_and(|n|n.unavailable || n.injured || n.card==2) {continue;}
        run.scene.actor=p.id;run.scene.ball=p.id;run.scene.action="precision".into();run.ball=Some(p.id);run.ball_pos=point(p);
        let mut bounds=[[0;2];8];
        for (index,bound) in bounds.iter_mut().enumerate() {
            run.context.restarts[team as usize].free_kick=index>=4;
            run.scene.target=[p.x+(if team==0 {1}else{-1})*(index%4+1) as i32,p.y];
            *bound=support(run.ordinary_shot_potential(a,false,"precision")?,p.giftedness,snapshot);
        }
        out.push(FinishingReserve{actor:p.id,name:p.name.clone(),support:bounds});
    }
    debug_assert!(run.raw.is_empty() && run.campaign_raw.is_empty());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::{player,context,snapshot};
    fn fixture()->(Scene,discipline::Captured,Snapshot) {
        let mut a=player(1,0,8,3,"F",1.,10.);a.attributes[0]=100.;
        let s:Scene=serde_json::from_value(serde_json::json!({"players":[a,
            player(101,1,11,3,"GK",40.,1.),player(102,1,9,3,"DF",20.,1.)],
            "actor":1,"ball":1,"target":[11,3],"action":"precision","rng":"normal","weather":"normal"})).unwrap();
        let r=snapshot(0);let c=context(&s,&r);(s,c,r)
    }
    #[test]
    fn reserve_support_matches_current_condition_kernel_at_each_distance_and_restart() {
        let (s,c,r)=fixture();
        for team in [0,1] {for class in ["F","AM"] {for mode in [0,1,3] {for giftedness in 0..=5 {
            let mut s=s.clone();let mut c=c.clone();let mut r=r.clone();r.low_random=mode;
            if team==1 {for p in &mut s.players {p.team=1-p.team;p.x=11-p.x;p.y=6-p.y;}c.restarts.swap(0,1);}
            s.players[0].class=class.into();s.players[0].giftedness=giftedness;s.players[0].energy=46.;
            c.players.get_mut(&s.players[0].id).unwrap().attribute_additions[0]=3.;
            let before=serde_json::to_vec(&(&s,&c,&r)).unwrap();
            let reserve=finishing_reserves(&s,&c,&r,team).unwrap();
            assert_eq!(reserve.len(),1);assert_eq!(before,serde_json::to_vec(&(&s,&c,&r)).unwrap());
            for free_kick in [false,true] {for distance in 1..=4 {
                let mut s=s.clone();let mut c=c.clone();
                s.players[0].x=if team==0 {11-distance}else{distance};s.players[0].y=3;
                c.restarts[team as usize].free_kick=free_kick;
                let route=precision_routes(&s,&c,&r,team).unwrap().remove(0);
                assert_eq!(reserve[0].support[distance as usize-1+if free_kick {4}else{0}],route.rolls);
            }}
        }}}}
    }
    #[test]
    fn shared_kernel_matches_executed_shot_contests_without_mutating_inputs() {
        let (mut s,_,_)=fixture();
        for (class,weather,energy) in [("F","normal",100.),("AM","rain",73.),("F","snow",46.)] {
            s.players[0].class=class.into();s.players[0].energy=energy;s.weather=weather.into();
            for word in [0,u32::MAX] {for power in [false,true] {
                s.action=if power {"power"}else{"precision"}.into();
                let r=snapshot(word);let c=context(&s,&r);
                let before=serde_json::to_value((&s,&c,&r)).unwrap();
                let p=routes(&s,&c,&r,0,power).unwrap().remove(0);
                let replay=forecast(&s,&r,&c).unwrap();
                let mut checked=0;
                for stage in &replay.stages {
                    if let (Some(values),Some(id))=(stage.potentials,stage.opponent) {
                        let d=p.blockers.iter().find(|d|d.id==id).expect("Executor defender absent from matchup");
                        assert_eq!(values,[p.potential,d.potential]);checked+=1;
                    }
                }
                assert!(checked>0);assert_eq!(before,serde_json::to_value((&s,&c,&r)).unwrap());
            }}
        }
    }
    #[test]
    fn power_retains_the_attack_but_faces_its_own_defensive_factors() {
        let (s,c,r)=fixture();let precision=precision_routes(&s,&c,&r,0).unwrap().remove(0);
        let power=power_routes(&s,&c,&r,0).unwrap().remove(0);
        assert_eq!(precision.potential,power.potential);assert_eq!(precision.rolls,power.rolls);
        assert_eq!(precision.blockers.len(),power.blockers.len());
        assert!(power.blockers.iter().all(|d|d.potential>precision.blockers.iter().find(|p|p.id==d.id).unwrap().potential));
    }
    #[test]
    fn stronger_precision_screen_can_weaken_power_screen_after_a_normal_move() {
        let mut attacker=player(101,1,3,3,"F",1.,1.);attacker.attributes[0]=100.;
        let before:Scene=serde_json::from_value(serde_json::json!({"players":[attacker,
            player(1,0,0,3,"GK",40.,1.),player(2,0,2,3,"D",85.,1.),player(3,0,3,4,"D",16.,1.)],
            "actor":101,"ball":101,"target":[0,3],"action":"precision","rng":"normal","weather":"normal"})).unwrap();
        let mut after=before.clone();after.players.iter_mut().find(|p|p.id==2).unwrap().y=2;
        let rng=snapshot(0);let mut values=vec![];
        for scene in [&before,&after] {
            let c=context(scene,&rng);
            let precision=precision_routes(scene,&c,&rng,1).unwrap().remove(0);
            let power=power_routes(scene,&c,&rng,1).unwrap().remove(0);
            let at=|r:&PrecisionRoute|r.blockers.iter().find(|d|d.intercept_at==[2,3]).unwrap().potential;
            values.push((at(&precision),at(&power)));
        }
        assert_eq!(values,vec![(55,85),(56,81)]);
    }
    #[test]
    fn distance_am_adjustment_and_native_talent_floor_are_distinct_effects() {
        let (mut s,mut c,mut r)=fixture();
        let p=precision_routes(&s,&c,&r,0).unwrap().remove(0);assert_eq!(p.potential,50);
        s.players[0].class="AM".into();
        assert_eq!(precision_routes(&s,&c,&r,0).unwrap()[0].potential,75);
        s.players[0].class="F".into();s.players[0].x=9;s.players[2].y=2;
        assert_eq!(precision_routes(&s,&c,&r,0).unwrap()[0].potential,80);
        s.players[0].x=8;s.players[0].giftedness=5;r.low_random=3;
        let p=precision_routes(&s,&c,&r,0).unwrap().remove(0);
        assert_eq!(p.potential,50);assert_eq!(p.rolls,[30,49]);
        r.low_random=0;assert_eq!(precision_routes(&s,&c,&r,0).unwrap()[0].rolls,[1,49]);
        c.restarts[0].free_kick=true;
        assert_eq!(precision_routes(&s,&c,&r,0).unwrap()[0].potential,100);
    }
    #[test]
    fn envelope_contains_source_rolls_with_history_and_favourable_modes() {
        for mode in 0..=3 {for gift in 0..=5 {for potential in 1..=80 {
            let mut r=snapshot(0x93a12bc7);r.low_random=mode;r.balanced=true;r.human=[true,false];
            let bound=support(potential,gift,&r);
            for _ in 0..3 {
                let actual=r.roll(potential,gift,0,&mut vec![]);
                assert!((bound[0]..=bound[1]).contains(&actual));
            }
        }}}
    }
    #[test]
    fn both_sides_are_oriented_and_unavailable_players_do_not_create_options() {
        let (mut s,mut c,r)=fixture();
        assert_eq!(precision_routes(&s,&c,&r,0).unwrap()[0].goal,[11,3]);
        assert!(precision_routes(&s,&c,&r,1).unwrap().is_empty());
        s.players[0].team=1;s.players[0].x=3;
        assert_eq!(precision_routes(&s,&c,&r,1).unwrap()[0].goal,[0,3]);
        c.players.get_mut(&1).unwrap().unavailable=true;
        assert!(precision_routes(&s,&c,&r,1).unwrap().is_empty());
    }
}
