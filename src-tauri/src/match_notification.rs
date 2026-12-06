//! Native UI notifications share the campaign/global VM generator. Their
//! photo-pose shuffles therefore affect later mechanical randomness.
use crate::draw_forecast::Generator;

/// tactic_msg.show -> load_card -> photo_change.render_card (lines 89–90).
/// A new card notification has no explicit pose, so intrnd consumes one global
/// word. The discarded photograph index does not affect match mechanics.
pub(crate) fn card(generator: &mut Generator, raw: &mut Vec<u32>) {
    raw.push(generator.next());
}

/// tactic_msg.load(change) -> photo_change.select_pose: shuffle every pose
/// group once per notification, regardless of the number of replaced players.
/// Counts come from the installed photo_change.pose_info constant table;
/// see research/extract_notification_pose_info.py and the native source audit.
pub(crate) fn substitution(generator: &mut Generator) {
    let groups: Vec<(String, usize)> = serde_json::from_str(include_str!(
        "../data/notification-photo-poses.json"
    )).expect("Audited native notification pose counts");
    let mut raw = vec![];
    for (_, count) in groups {
        let poses: Vec<_> = (0..count).collect();
        let _ = generator.random_sequence(&poses, &mut raw);
    }
}
