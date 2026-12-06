//! Offline per-tackler capture-finder audit. Never accesses the game process.
use ftag_editor::{discipline::Captured, draw_forecast, native_ai, native_ai_capture as capture,
    native_ai_capture_routes as routes, native_ai_flight, native_ai_map::Map,
    native_ai_plan, native_ai_rank, native_ai_skill::LocalContext, native_ai_values,
    play_calculator::Scene};
use std::io::{self, Read};
#[derive(serde::Deserialize)]
struct Input { scene: Scene, contact_context: Captured, native_ai_snapshot: native_ai::Snapshot }
struct LoggedHost { inner: ftag_editor::native_ai_menu::MovementHost, calls: Vec<serde_json::Value> }
impl ftag_editor::native_ai_reach::Host<native_ai_plan::Item> for LoggedHost {
    fn enumerate(&mut self, map: &Map, actor: usize, ball: bool, fast: bool, depth: usize)
        -> Result<Vec<ftag_editor::native_ai_reach::Command<native_ai_plan::Item>>, String> {
        let list = self.inner.enumerate(map, actor, ball, fast, depth)?;
        self.calls.push(serde_json::json!({"actor":map.players[actor].field_id,
            "origin":origin(&map.players[actor].values)?,
            "depth":depth,"ball":ball,"fast":fast,"destinations":list.iter().map(|c|c.destination).collect::<Vec<_>>(),
            "basic":list.iter().filter(|c|matches!(c.payload,native_ai_plan::Item::Movement(_))).count(),
            "bonus":list.iter().filter(|c|matches!(c.payload,native_ai_plan::Item::SpecialMove(_))).count()}));
        Ok(list)
    }
}
fn origin(value: &ftag_editor::roster::Value) -> Result<Vec<f32>, String> {
    use ftag_editor::roster::Value;
    let entries = match value { Value::Object(v) | Value::Table(v) => v,
        _ => return Err("Invalid native player object".into()) };
    let (_, Value::Vector(p)) = entries.iter().find(|(k,_)|k == "p").ok_or("Missing player position")?
        else { return Err("Invalid player position".into()); };
    Ok(p.clone())
}
fn available(value: &ftag_editor::roster::Value) -> Result<bool, String> {
    use ftag_editor::roster::Value;
    let entries = match value { Value::Object(v) | Value::Table(v) => v,
        _ => return Err("Invalid native player object".into()) };
    let enabled = entries.iter().find(|(k,_)| k == "on").ok_or("Missing native availability")?;
    let Value::Number(on) = enabled.1 else { return Err("Invalid native availability".into()); };
    Ok(on != 0.)
}
fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
    let i: Input = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let side = i.contact_context.active_team();
    let mut map = Map::from_match(&i.scene, &i.contact_context, side)?;
    let local = LocalContext::from_match(&map, &i.contact_context, i.scene.genius_factor as f32)?;
    let flight = native_ai_flight::Context::from_match(&map, &i.contact_context)?;
    let context = capture::Context::from_match(&map, &i.contact_context)?.ok_or("No capture target")?;
    let time = native_ai::time_info(&i.contact_context, side)?;
    let priorities = routes::priorities(&map, &context, None)?;
    let mut rng: draw_forecast::Generator = i.native_ai_snapshot.generator.clone();
    map.initialize(&[])?;
    let mut raw = vec![];
    let mut audit = vec![];
    let mut count = 0;
    for actor in priorities.tackling {
        map.revert(None)?;
        if !available(&map.players[actor].values)? { continue; }
        let before = rng.index;
        let mut reach_rng = rng.clone();
        let mut host = LoggedHost { inner: ftag_editor::native_ai_menu::MovementHost {
            enable_skill:context.enable_skill, age:0., local:Some(local.clone()) }, calls:vec![] };
        let one = ftag_editor::native_ai_reach::find(&map,actor,false,1,time.point_left,&mut reach_rng,&mut host)?;
        let one_calls = std::mem::take(&mut host.calls);
        let two = ftag_editor::native_ai_reach::find(&map,actor,false,2,time.point_left,&mut reach_rng,&mut host)?;
        let joined = routes::join(&map, actor, &context, 0., time.point_left, Some(&local), &mut rng)?;
        if joined.raw.len() != one.raw.len()+two.raw.len() || rng.index != reach_rng.index {
            return Err("Capture join differs from its audited reach searches".into());
        }
        let join_draws = joined.raw.len();
        raw.extend(joined.raw);
        let base_plans = joined.plans;
        let mut plans = base_plans.clone();
        let mut pressers = vec![];
        let mut pressing = vec![];
        for &other in &priorities.pressing {
            if other == actor || !available(&map.players[other].values)? { continue; }
            pressers.push(other);
            let press = ftag_editor::native_ai_pressing::join(&map, &pressers,
                context.ball_position, 0., time.point_left, &local, context.enable_skill, &mut rng)?;
            pressing.push(serde_json::json!({"pressers":pressers.iter().map(|&p|map.players[p].field_id).collect::<Vec<_>>(),
                "draws":press.raw.len(),"plans":press.plans.len(),"index":rng.index}));
            raw.extend(press.raw);
            plans.extend(ftag_editor::native_ai_merge::combine(&press.plans, &base_plans));
            if pressers.len() == 2 { break; }
        }
        let scored = if plans.is_empty() { vec![] } else {
            native_ai_plan::rank(&mut map, &plans, &native_ai_plan::Context {
                points: time.point_left, initial_ball: context.ball_position, focal_player: actor,
                flight: flight.clone(), skill: Some(local.clone()), capture: Some(context),
            }, native_ai_rank::Context { category: native_ai_values::Category::Capture,
                turn_left: time.turn_left, own_goal: [if side == 0 {0} else {11},3], restart: Default::default() })?
        };
        let best = scored.first().map(|p|p.value);
        let representatives = if scored.is_empty() { vec![] } else {
            native_ai_rank::filter_list4(&scored, None)?.into_iter().take(20)
                .map(|index| {
                    let row = &scored[index];
                    let items = row.steps.iter().filter_map(|s| s.payload).collect::<Vec<_>>();
                    ftag_editor::native_ai_adapter::portable_action(row.value, &items)
                }).collect::<Result<Vec<_>, _>>()?
        };
        let noise_eligible = scored.iter().filter(|p| p.value >=
            native_ai_values::parameters(native_ai_values::Category::Capture).noise_min).count();
        let noise_candidates = scored.iter().filter(|p| p.value >=
            native_ai_values::parameters(native_ai_values::Category::Capture).noise_min)
            .map(|row| {
                let items = row.steps.iter().filter_map(|s| s.payload).collect::<Vec<_>>();
                let action = ftag_editor::native_ai_adapter::portable_action(row.value, &items)?;
                let bonuses = items.iter().map(|item| match item {
                    native_ai_plan::Item::Pressing(c) => c.bonus,
                    native_ai_plan::Item::Capture(c) => c.bonus,
                    _ => 0.,
                }).collect::<Vec<_>>();
                let features = row.features.map(|f| serde_json::json!({
                    "chance":f.chance,"remaining_points":f.act,"line":f.line,"extra":f.extra}));
                Ok(serde_json::json!({"input_index":row.input_index,"action":action,
                    "preliminary_bonuses":bonuses,"features":features}))
            }).collect::<Result<Vec<_>,String>>()?;
        count += scored.len();
        audit.push(serde_json::json!({"actor":map.players[actor].field_id,"before":before,
            "join_draws":join_draws,"one":{"draws":one.raw.len(),"calls":one_calls},
            "two":{"draws":two.raw.len(),"calls":host.calls},
            "pressing":pressing,"after":rng.index,"candidates":scored.len(),"best":best,
            "noise_eligible":noise_eligible,"noise_candidates":noise_candidates,
            "log_representatives":representatives}));
        if best.is_some_and(|v| v > 180.) { break; }
    }
    let mut normal_rng = i.native_ai_snapshot.generator.clone();
    let normal_map = Map::from_match(&i.scene, &i.contact_context, side)?;
    let normal = routes::find(&normal_map, &context, time.point_left, time.turn_left,
        &local, &flight, None, &mut normal_rng)?;
    if normal.raw != raw || normal.ranked.len() != count
        || serde_json::to_value(normal_rng).unwrap() != serde_json::to_value(&rng).unwrap() {
        return Err("Diagnostic replay differs from the production capture finder".into());
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({"audit":audit,
        "draws":raw.len(),"index":rng.index,"candidates":count,"points":time.point_left})).map_err(|e|e.to_string())?);
    Ok(())
}
