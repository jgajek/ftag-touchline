//! Native ask_pass_update_team and block_view_update_team bookkeeping.
use crate::{
    discipline::Captured,
    format::Result,
    play_calculator::{point, Scene},
    turn_patches::Effect,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Support {
    pub help: Option<Help>,
    pub block_view: Vec<View>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Help {
    pub source: u32,
    pub target: u32,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub source: u32,
    pub target: u32,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub ball: [i32; 2],
}

fn cancel_view(
    s: &mut Scene,
    c: &mut Captured,
    team: usize,
    source: u32,
    ball: Option<u32>,
) -> Result<Vec<Effect>> {
    let Some(support) = c.restarts[team].support.as_mut() else {
        return Ok(vec![]);
    };
    let mut removed = vec![];
    // Native cancellation traverses records backwards, and for each removes
    // only the FIRST matching source patch on the opposing target.
    for i in (0..support.block_view.len()).rev() {
        if support.block_view[i].source == source {
            removed.push(support.block_view.remove(i));
        }
    }
    let mut events = vec![];
    let active_team = c.active_team();
    for view in removed {
        let i = s
            .players
            .iter()
            .position(|p| p.id == view.target)
            .ok_or("Missing goalkeeper-view target")?;
        let source = s
            .players
            .iter()
            .position(|p| p.id == view.source)
            .ok_or("Missing goalkeeper-view source")?;
        let n = c
            .players
            .get_mut(&view.target)
            .ok_or("Missing goalkeeper-view player context")?;
        let mut patches = n
            .native_patches
            .clone()
            .ok_or("Missing goalkeeper-view patch state")?;
        if let Some(j) = patches
            .iter()
            .position(|p| p.id == "block_view" && p.source == Some(view.source))
        {
            patches.remove(j);
            // Native update_man uses cached has_ball/team_turn flags here;
            // set_ball updates team ownership AFTER these callbacks.
            let flags = n
                .attribute_model
                .as_ref()
                .map(|m| (m.has_ball, m.team_turn));
            let refresh_team =
                flags.map_or(
                    active_team,
                    |v| if v.1 { s.players[i].team } else { u8::MAX },
                );
            crate::turn_patches::replace(&mut s.players[i], n, patches, s.genius_factor)?;
            crate::turn_patches::refresh_player(
                &mut s.players[i],
                n,
                &s.weather,
                flags.map_or(ball, |v| v.0.then_some(view.target)),
                refresh_team,
                c.game.teams[1 - team].red_cards,
                s.genius_factor,
            )?;
        }
        events.push(Effect {
            player: source,
            target: Some(i),
            detail: "Goalkeeper-view effect ends".into(),
        });
    }
    Ok(events)
}

/// action.set_ball cancels BOTH sides' support moves, then cancels only
/// goalkeeper-view records sourced by the player taking possession.
pub(crate) fn cancel_for_set(
    s: &mut Scene,
    c: &mut Captured,
    target: usize,
) -> Result<Vec<Effect>> {
    let id = s.players[target].id;
    let team = s.players[target].team as usize;
    let mut effects = vec![];
    for r in &mut c.restarts {
        if let Some(help) = r.support.as_mut().and_then(|v| v.help.take()) {
            let i = s
                .players
                .iter()
                .position(|p| p.id == help.target)
                .ok_or("Missing supporting-run target")?;
            effects.push(Effect {
                player: i,
                target: None,
                detail: "Supporting run cancelled on ball collection".into(),
            });
        }
    }
    effects.extend(cancel_view(s, c, team, id, Some(id))?);
    Ok(effects)
}

/// action.reset_ball cancels help on both sides but retains view records
/// until block_view_update_team observes the changed team ball slot.
pub(crate) fn cancel_for_reset(s: &Scene, c: &mut Captured) -> Result<Vec<Effect>> {
    let mut effects = vec![];
    for r in &mut c.restarts {
        if let Some(help) = r.support.as_mut().and_then(|v| v.help.take()) {
            let i = s
                .players
                .iter()
                .position(|p| p.id == help.target)
                .ok_or("Missing supporting-run target")?;
            effects.push(Effect {
                player: i,
                target: None,
                detail: "Supporting run cancelled on ball release".into(),
            });
        }
    }
    Ok(effects)
}

pub(crate) fn update(s: &mut Scene, c: &mut Captured, ball: Option<u32>) -> Result<Vec<Effect>> {
    let mut events = vec![];
    for team in 0..2 {
        // The native local starts as null. Only this side's possession fills
        // it; losing possession therefore cancels every view record even
        // when the other side takes the ball on exactly the same tile.
        let tile = ball
            .and_then(|id| {
                s.players
                    .iter()
                    .find(|p| p.id == id && p.team as usize == team)
            })
            .map(point);
        let Some(support) = c.restarts[team].support.as_mut() else {
            continue;
        };
        if support
            .help
            .as_ref()
            .is_some_and(|h| ball != Some(h.source))
        {
            let help = support.help.take().unwrap();
            let i = s
                .players
                .iter()
                .position(|p| p.id == help.target)
                .ok_or("Missing supporting-run target")?;
            events.push(Effect {
                player: i,
                target: None,
                detail: "Supporting run cancelled after possession changes".into(),
            });
        }
        let sources: Vec<_> = support
            .block_view
            .iter()
            .rev()
            .filter(|v| Some(v.ball) != tile)
            .map(|v| v.source)
            .collect();
        for source in sources {
            events.extend(cancel_view(s, c, team, source, ball)?);
        }
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::match_attributes::Patch;
    fn fixture() -> (Scene, Captured) {
        let (mut s, mut c) = crate::arrangements::tests::fixture();
        for n in c.players.values_mut() {
            n.native_patches = Some(vec![]);
        }
        c.restarts[0].turns_remaining = 2.;
        c.restarts[1].turns_remaining = 0.;
        c.restarts[0].support = Some(Support {
            help: Some(Help {
                source: 2,
                target: 1,
                p0: [0, 3],
                p1: [1, 2],
            }),
            block_view: vec![View {
                source: 2,
                target: 101,
                p0: [7, 3],
                p1: [11, 3],
                ball: point(&s.players[1]),
            }],
        });
        c.restarts[1].support = Some(Support::default());
        c.players.get_mut(&101).unwrap().native_patches = Some(vec![Patch {
            id: "block_view".into(),
            source: Some(2),
            boost_param: -0.5,
            modeled: true,
            ..Default::default()
        }]);
        crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
        (s, c)
    }
    #[test]
    fn unchanged_owner_and_tile_keep_support_and_view_effects() {
        let (mut s, mut c) = fixture();
        assert!(update(&mut s, &mut c, Some(2)).unwrap().is_empty());
        assert!(c.restarts[0].support.as_ref().unwrap().help.is_some());
        assert_eq!(c.players[&101].native_patches.as_ref().unwrap().len(), 1);
    }
    #[test]
    fn reset_callback_cancels_help_but_defers_view_removal_until_team_update() {
        let (mut s, mut c) = fixture();
        let attributes = crate::play_calculator::effective_attributes(&s.players[2], &s.weather);
        let events = cancel_for_reset(&s, &mut c).unwrap();
        assert_eq!(events.len(), 1);
        assert!(c.restarts[0].support.as_ref().unwrap().help.is_none());
        assert_eq!(c.players[&101].native_patches.as_ref().unwrap().len(), 1);
        assert_eq!(
            crate::play_calculator::effective_attributes(&s.players[2], &s.weather),
            attributes
        );
        assert_eq!(update(&mut s, &mut c, None).unwrap().len(), 1);
        assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
    }
    #[test]
    fn same_tile_possession_change_cancels_help_but_preserves_view() {
        let (mut s, mut c) = fixture();
        s.players[0].x = s.players[1].x;
        s.players[0].y = s.players[1].y;
        let positions: Vec<_> = s.players.iter().map(point).collect();
        let rng = serde_json::to_value(&c.campaign_generator).unwrap();
        let e = update(&mut s, &mut c, Some(1)).unwrap();
        assert_eq!(e.len(), 1);
        assert!(c.restarts[0].support.as_ref().unwrap().help.is_none());
        assert_eq!(c.players[&101].native_patches.as_ref().unwrap().len(), 1);
        assert_eq!(positions, s.players.iter().map(point).collect::<Vec<_>>());
        assert_eq!(rng, serde_json::to_value(&c.campaign_generator).unwrap());
    }
    #[test]
    fn moved_ball_removes_view_and_rebuilds_clamped_keeper_attributes() {
        let (mut s, mut c) = fixture();
        // Two sources reduce the scale to zero; cancelling just one must
        // rebuild from the baseline rather than invert clamped attributes.
        c.players
            .get_mut(&101)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap()
            .push(Patch {
                id: "block_view".into(),
                source: Some(1),
                boost_param: -0.5,
                modeled: true,
                ..Default::default()
            });
        crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
        assert_eq!(
            crate::play_calculator::max_roll(
                crate::play_calculator::effective_attributes(&s.players[2], &s.weather)[3]
            ),
            1
        );
        s.players[1].x += 1;
        let e = update(&mut s, &mut c, Some(2)).unwrap();
        assert_eq!(e.len(), 1);
        assert!(c.restarts[0].support.as_ref().unwrap().help.is_some());
        assert!(c.restarts[0]
            .support
            .as_ref()
            .unwrap()
            .block_view
            .is_empty());
        let patches = c.players[&101].native_patches.as_ref().unwrap();
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].source, Some(1));
        assert!(crate::play_calculator::effective_attributes(&s.players[2], &s.weather)[3] > 1.);
    }
    #[test]
    fn loose_ball_cancels_view_even_on_the_original_tile() {
        let (mut s, mut c) = fixture();
        c.ball_position = point(&s.players[1]);
        let e = update(&mut s, &mut c, None).unwrap();
        assert_eq!(e.len(), 2);
        assert!(c.restarts[0].support.as_ref().unwrap().help.is_none());
        assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
    }
    #[test]
    fn opposing_possession_on_same_tile_also_cancels_view() {
        let (mut s, mut c) = fixture();
        s.players[2].x = s.players[1].x;
        s.players[2].y = s.players[1].y;
        let e = update(&mut s, &mut c, Some(101)).unwrap();
        assert_eq!(e.len(), 2);
        assert!(c.restarts[0]
            .support
            .as_ref()
            .unwrap()
            .block_view
            .is_empty());
        assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
    }
    #[test]
    fn collection_cancels_both_support_moves_and_only_collectors_view_records() {
        let (mut s, mut c) = fixture();
        c.restarts[1].support.as_mut().unwrap().help = Some(Help {
            source: 101,
            target: 102,
            p0: [9, 3],
            p1: [8, 2],
        });
        c.restarts[0]
            .support
            .as_mut()
            .unwrap()
            .block_view
            .push(View {
                source: 1,
                target: 101,
                p0: [1, 3],
                p1: [11, 3],
                ball: point(&s.players[1]),
            });
        c.players
            .get_mut(&101)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap()
            .push(Patch {
                id: "block_view".into(),
                source: Some(1),
                boost_param: -0.5,
                modeled: true,
                ..Default::default()
            });
        c.players.get_mut(&2).unwrap().offside = false;
        c.ball_hand = true;
        let mut rng: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        let before = serde_json::to_value(&rng).unwrap();
        let mut raw = vec![];
        let tile = point(&s.players[1]);
        let take = crate::possession::acquire(&mut s, &mut c, &mut rng, &mut raw, tile, 0)
            .unwrap()
            .unwrap();
        assert_eq!(take.target, 1);
        assert!(take.offside.is_none());
        assert_eq!(take.effects.len(), 3);
        assert!(raw.is_empty());
        assert_eq!(before, serde_json::to_value(&rng).unwrap());
        assert!(!c.ball_hand);
        assert!(c.players.values().all(|p| !p.offside && !p.reject_ball));
        assert!(c
            .restarts
            .iter()
            .all(|r| r.support.as_ref().unwrap().help.is_none()));
        let views = &c.restarts[0].support.as_ref().unwrap().block_view;
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].source, 1);
        assert_eq!(
            c.players[&101].native_patches.as_ref().unwrap()[0].source,
            Some(1)
        );
    }
}
