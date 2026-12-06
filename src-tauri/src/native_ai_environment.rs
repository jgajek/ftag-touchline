//! Source-derived native trace context factories. Physical team identities
//! remain stable when viewing a projected board from the opposing side.
use crate::{
    discipline::Captured, format::Result, native_ai_attack, native_ai_flight, native_ai_map::Map,
    native_ai_plan, native_ai_skill::LocalContext, play_calculator::Scene,
};
pub struct Environment<'a> {
    pub scene: &'a Scene,
    pub context: &'a Captured,
}
impl Environment<'_> {
    pub fn local(&self, map: &Map) -> Result<LocalContext> {
        LocalContext::from_match(map, self.context, self.scene.genius_factor as f32)
    }
    pub fn flight(&self, map: &Map) -> Result<native_ai_flight::Context> {
        native_ai_flight::Context::from_match(map, self.context)
    }
    pub fn attack(&self, map: &Map, actor: usize) -> Result<native_ai_attack::Context> {
        let own = map.own_team as usize;
        let r = &self.context.restarts[own];
        let local = self.local(map)?;
        let flight = self.flight(map)?;
        let wall = flight
            .walls
            .iter()
            .find(|w| map.players[w.player].field_id / 100 != own as u32)
            .map(|w| w.position);
        Ok(native_ai_attack::Context {
            actor,
            keeper: map
                .players
                .iter()
                .position(|p| p.field_id / 100 != own as u32)
                .ok_or("Missing native defending goalkeeper slot")?,
            carrier: local.ball[own],
            out_kick: r.throw_in,
            first_move: r.first_move,
            breach_kick: r.free_kick,
            trick_used: r
                .trick_used
                .ok_or("Native AM trick state was not captured")?
                != 0,
            corner_kick: r.corner,
            enable_skill: crate::native_ai::time_info(self.context, map.own_team)?.enable_skill,
            use_kick: true,
            use_corner_kick: true,
            wall,
            walls: flight.walls.iter().map(|w| w.position).collect(),
            age: 0.,
            local: Some(local),
        })
    }
    pub fn plan(&self, map: &Map, actor: usize, points: f32) -> Result<native_ai_plan::Context> {
        Ok(native_ai_plan::Context {
            points,
            initial_ball: self.context.ball_position,
            focal_player: actor,
            flight: self.flight(map)?,
            skill: Some(self.local(map)?),
            capture: crate::native_ai_capture::Context::from_match(map, self.context)?,
        })
    }
}
pub fn inverted(map: &Map) -> Result<Map> {
    let team = 1 - map.own_team;
    let order = (0..map.players.len())
        .filter(|&i| map.players[i].field_id / 100 == team as u32)
        .chain((0..map.players.len()).filter(|&i| map.players[i].field_id / 100 != team as u32))
        .collect::<Vec<_>>();
    // trace.init(invert=1) enables both teams before backup_map. This is
    // hypothetical availability only; the committed match remains unchanged.
    let players = order
        .iter()
        .map(|&i| {
            let mut man = map.players[i].clone();
            man.values.put("on", crate::roster::Value::Number(1.))?;
            Ok(man)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut out = Map::new(players, team)?;
    out.wall_squares = map.wall_squares.clone();
    if let Some(refresh) = &map.refresh {
        let mut refresh = refresh.clone();
        refresh.patches = order.iter().map(|&i| refresh.patches[i].clone()).collect();
        out.refresh = Some(refresh);
    }
    out.initialize(&[])?;
    Ok(out)
}
