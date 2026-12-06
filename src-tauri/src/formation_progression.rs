//! Geometric ordinary-pass connectivity, not legal or safe delivery forecasts.
use crate::{format::Result,simulation::State,simulation_search,movement::PrecisionRoute};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet,VecDeque};
#[derive(Clone,Debug,Serialize)]
pub struct Connection {pub manage_id:usize,pub name:String,pub minimum_passes:Option<usize>}
#[derive(Clone,Debug,Serialize)]
pub struct Network {pub ordinary_pass_range:i32,pub from_goalkeeper:Vec<Connection>}
/// Directed links at an unchanged board, assuming foot possession at each source.
/// Neither sequential execution nor retention after defender movement is proved.
#[derive(Clone,Debug,Serialize)]
pub struct DeliveryConnection {pub manage_id:usize,pub name:String,
 pub possible_hops:Option<usize>,pub uncontested_hops:Option<usize>,pub ceiling_clear_hops:Option<usize>}
#[derive(Clone,Debug,Serialize)]
pub struct DeliveryNetwork {pub routes:Vec<crate::movement::GroundRoute>,pub from_goalkeeper:Vec<DeliveryConnection>,pub uncontested_links:Vec<DeliveryLink>}
#[derive(Clone,Debug,Serialize)]
pub struct DeliveryLink {pub source_manage_id:usize,pub receiver_manage_id:usize,pub source:String,pub receiver:String}
impl DeliveryNetwork {
 pub fn lost_uncontested_links(&self,old:&Self)->Vec<DeliveryLink> {
  let current=self.uncontested_links.iter().map(|p|(p.source_manage_id,p.receiver_manage_id)).collect::<BTreeSet<_>>();
  old.uncontested_links.iter().filter(|p|!current.contains(&(p.source_manage_id,p.receiver_manage_id))).cloned().collect()
 }
}
fn canonical_links(state:&State,routes:&[crate::movement::GroundRoute])->Result<Vec<DeliveryLink>> {
 let side=simulation_search::human_side(state)?;
 let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing delivery identities")?;
 let ids=roster.active.iter().map(|p|(p.field_id,p.manage_id as usize)).collect::<BTreeMap<_,_>>();
 if ids.len()!=roster.active.len() || ids.values().collect::<BTreeSet<_>>().len()!=ids.len() {return Err("Ambiguous delivery identities".into());}
 let mut links=vec![];
 for p in routes.iter().filter(|p|p.uncontested) {
  links.push(DeliveryLink{source_manage_id:*ids.get(&p.actor).ok_or("Missing delivery source identity")?,
   receiver_manage_id:*ids.get(&p.receiver).ok_or("Missing delivery receiver identity")?,source:p.name.clone(),receiver:p.receiver_name.clone()});
 }
 links.sort_by_key(|p|(p.source_manage_id,p.receiver_manage_id));Ok(links)
}
pub(crate) fn directed_hops(routes:&[crate::movement::GroundRoute],root:u32,accept:impl Fn(&crate::movement::GroundRoute)->bool)->BTreeMap<u32,usize> {
 let mut edges=BTreeMap::<u32,Vec<u32>>::new();
 for route in routes.iter().filter(|p|accept(p)) {edges.entry(route.actor).or_default().push(route.receiver);}
 let mut distance=BTreeMap::from([(root,0)]);let mut queue=VecDeque::from([root]);
 while let Some(a)=queue.pop_front() {
  for &b in edges.get(&a).into_iter().flatten() {
   if !distance.contains_key(&b) {distance.insert(b,distance[&a]+1);queue.push_back(b);}
  }
 }
 distance
}
pub fn analyse_delivery(state:&State,shots:&[PrecisionRoute])->Result<DeliveryNetwork> {
 let side=simulation_search::human_side(state)?;
 let active=|p:&&crate::play_calculator::Footballer|p.team as usize==side && !p.wall
  && !state.contact_context.players.get(&p.id).is_some_and(|n|n.unavailable || n.injured || n.card==2);
 let root=state.scene.players.iter().filter(active).find(|p|p.is_goalkeeper()).ok_or("Delivery network has no active goalkeeper")?.id;
 let routes=crate::movement::ground_routes(&state.scene,&state.contact_context,&state.draw_snapshot,side as u8)?;
 let possible=directed_hops(&routes,root,|p|p.can_beat_contest_floors);
 let uncontested=directed_hops(&routes,root,|p|p.uncontested);
 let ceiling=directed_hops(&routes,root,|p|p.clears_contest_ceilings);
 let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing delivery-network identities")?;
 let mut from_goalkeeper=vec![];
 for shot in shots {
  let manage_id=roster.active.iter().find(|p|p.field_id==shot.actor).ok_or("Missing delivery target identity")?.manage_id as usize;
  from_goalkeeper.push(DeliveryConnection{manage_id,name:shot.name.clone(),possible_hops:possible.get(&shot.actor).copied(),
   uncontested_hops:uncontested.get(&shot.actor).copied(),ceiling_clear_hops:ceiling.get(&shot.actor).copied()});
 }
 let uncontested_links=canonical_links(state,&routes)?;
 from_goalkeeper.sort_by_key(|p|p.manage_id);Ok(DeliveryNetwork{routes,from_goalkeeper,uncontested_links})
}
fn range()->i32 {
    static VALUE:std::sync::OnceLock<i32>=std::sync::OnceLock::new();
    *VALUE.get_or_init(||serde_json::from_str::<serde_json::Value>(include_str!("../data/ground-pass.json"))
        .expect("Native ordinary-pass definitions")["pass"]["range"].as_f64().expect("Native ordinary-pass range") as i32)
}
fn hops(positions:&[[i32;2]],root:usize,range:i32)->Vec<Option<usize>> {
    let mut distance=vec![None;positions.len()];distance[root]=Some(0);let mut queue=VecDeque::from([root]);
    while let Some(a)=queue.pop_front() {
        for b in 0..positions.len() {
            let d=(positions[a][0]-positions[b][0]).abs().max((positions[a][1]-positions[b][1]).abs());
            if distance[b].is_none() && (1..=range).contains(&d) {
                distance[b]=Some(distance[a].unwrap()+1);queue.push_back(b);
            }
        }
    }
    distance
}
pub fn analyse(state:&State,shots:&[PrecisionRoute])->Result<Network> {
    let side=simulation_search::human_side(state)?;
    let players=state.scene.players.iter().filter(|p|p.team as usize==side && !p.wall
        && !state.contact_context.players.get(&p.id).is_some_and(|n|n.unavailable || n.injured || n.card==2)).collect::<Vec<_>>();
    let root=players.iter().position(|p|p.is_goalkeeper()).ok_or("Passing network has no active goalkeeper")?;
    let positions=players.iter().map(|p|[p.x,p.y]).collect::<Vec<_>>();let distance=hops(&positions,root,range());
    let roster=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing passing-network identities")?;
    let mut from_goalkeeper=vec![];
    for shot in shots {
        let index=players.iter().position(|p|p.id==shot.actor).ok_or("Passing target is not active")?;
        let manage_id=roster.active.iter().find(|p|p.field_id==shot.actor).ok_or("Missing passing target identity")?.manage_id as usize;
        from_goalkeeper.push(Connection{manage_id,name:shot.name.clone(),minimum_passes:distance[index]});
    }
    from_goalkeeper.sort_by_key(|p|p.manage_id);
    Ok(Network{ordinary_pass_range:range(),from_goalkeeper})
}
impl Network {
    pub fn preserves(&self,old:&Self)->bool {
        let current=self.from_goalkeeper.iter().map(|p|(p.manage_id,p.minimum_passes)).collect::<BTreeMap<_,_>>();
        old.from_goalkeeper.iter().all(|p|match p.minimum_passes {
            None=>true,Some(hops)=>current.get(&p.manage_id).is_some_and(|n|n.is_some_and(|n|n<=hops)),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midfield_bridge_and_three_square_range_determine_minimum_passes() {
        assert_eq!(range(),3);
        let old=hops(&[[0,3],[2,3],[5,3],[8,3]],0,range());assert_eq!(old[3],Some(3));
        let lost=hops(&[[0,3],[2,3],[2,4],[8,3]],0,range());assert_eq!(lost[3],None);
        let alternative=hops(&[[0,3],[1,3],[2,4],[5,3],[8,3]],0,range());assert_eq!(alternative[4],Some(3));
    }
    #[test]
    fn preservation_uses_campaign_identity_not_reassigned_field_slots() {
        let network=|id,hops|Network{ordinary_pass_range:3,from_goalkeeper:vec![Connection{manage_id:id,name:"Shooter".into(),minimum_passes:hops}]};
        let old=network(7,Some(3));assert!(network(7,Some(2)).preserves(&old));
        assert!(!network(7,Some(4)).preserves(&old));assert!(!network(7,None).preserves(&old));
        assert!(!network(8,Some(2)).preserves(&old));assert!(network(7,Some(4)).preserves(&network(7,None)));
    }
    #[test]
    fn delivery_links_survive_slot_rebinding_and_duplicate_display_names() {
        let mut s:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        let shots=crate::formation_matchup::assess(&s).unwrap().ordinary_shots;
        let old=analyse_delivery(&s,&shots).unwrap();assert!(!old.uncontested_links.is_empty());
        let mut routes=old.routes.clone();
        let side=simulation_search::human_side(&s).unwrap();
        for p in &mut s.contact_context.restarts[side].roster.as_mut().unwrap().active {p.field_id+=1000;}
        for p in &mut routes {p.actor+=1000;p.receiver+=1000;p.name="Same name".into();p.receiver_name="Same name".into();}
        let mut rebound=DeliveryNetwork{routes:vec![],from_goalkeeper:vec![],uncontested_links:canonical_links(&s,&routes).unwrap()};
        assert!(rebound.lost_uncontested_links(&old).is_empty());
        let removed=rebound.uncontested_links.remove(0);
        let lost=rebound.lost_uncontested_links(&old);assert_eq!(lost.len(),1);
        assert_eq!((lost[0].source_manage_id,lost[0].receiver_manage_id),(removed.source_manage_id,removed.receiver_manage_id));
    }
    #[test]
    fn equal_geometric_hops_can_hide_a_contested_midfield_link() {
        use crate::movement::tests::{player,context,snapshot};
        let mut s:crate::play_calculator::Scene=serde_json::from_value(serde_json::json!({"players":[
            player(1,0,0,3,"GK",1.,1.),player(2,0,2,3,"MF",1.,1.),player(3,0,5,3,"MF",1.,1.),player(4,0,8,3,"FW",1.,1.),
            player(101,1,4,3,"D",100.,1.),player(102,1,10,6,"D",1.,1.)],
            "actor":1,"ball":1,"action":"pass","target":[2,3],"rng":"normal","weather":"normal"})).unwrap();
        let rng=snapshot(0);let c=context(&s,&rng);
        let old=crate::movement::ground_routes(&s,&c,&rng,0).unwrap();
        assert_eq!(directed_hops(&old,1,|p|p.can_beat_contest_floors).get(&4),Some(&3));
        assert!(!directed_hops(&old,1,|p|p.uncontested).contains_key(&4));
        assert!(!directed_hops(&old,1,|p|p.clears_contest_ceilings).contains_key(&4));
        s.players[4].y=5;
        let new=crate::movement::ground_routes(&s,&c,&rng,0).unwrap();
        assert_eq!(directed_hops(&new,1,|p|p.uncontested).get(&4),Some(&3));
        assert_eq!(hops(&[[0,3],[2,3],[5,3],[8,3]],0,range())[3],Some(3));
    }
}
