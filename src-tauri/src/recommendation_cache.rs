//! Bounded exact-state reuse. Every live request still reads game memory first.
use crate::{
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::Scene,
    turn_search::{self, Evaluation, Options},
};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    sync::{Mutex, OnceLock},
    time::Instant,
};
struct Cache<T> {
    entries: VecDeque<([u8; 32], T)>,
}
impl<T: Clone> Cache<T> {
    fn new() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }
    fn get(&mut self, key: [u8; 32]) -> Option<T> {
        let at = self.entries.iter().position(|(k, _)| *k == key)?;
        let entry = self.entries.remove(at)?;
        let result = entry.1.clone();
        self.entries.push_front(entry);
        Some(result)
    }
    fn insert(&mut self, key: [u8; 32], value: T) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push_front((key, value));
        self.entries.truncate(4);
    }
}
fn fingerprint(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    options: &Options,
    native_ai: Option<&crate::native_ai::Snapshot>,
) -> Result<[u8; 32]> {
    let data = serde_json::to_vec(&(scene, snapshot, context, options, native_ai,crate::match_execution::private_fields(context)))
        .map_err(|e| e.to_string())?;
    Ok(Sha256::digest(data).into())
}
pub fn evaluate(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    options: Options,
) -> Result<Evaluation> {
    evaluate_with_ai(scene, snapshot, context, options, None)
}
/// Native AI state participates in reuse independently of the match/campaign
/// generators. Receiving it does not by itself imply native-policy coverage.
pub fn evaluate_with_ai(
    scene: &Scene,
    snapshot: &Snapshot,
    context: &Captured,
    options: Options,
    native_ai: Option<&crate::native_ai::Snapshot>,
) -> Result<Evaluation> {
    static CACHE: OnceLock<Mutex<Cache<Evaluation>>> = OnceLock::new();
    let start = Instant::now();
    if let Some(ai) = native_ai {
        ai.validate()?;
    }
    let key = fingerprint(scene, snapshot, context, &options, native_ai)?;
    // Single flight avoids duplicate expensive work from simultaneous requests.
    // This lock runs on the command's blocking worker, never the WebView thread.
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(Cache::new()))
        .lock()
        .map_err(|e| e.to_string())?;
    let mut result = if let Some(mut result) = cache.get(key) {
        result.cache_hit = true;
        result
    } else {
        let result = turn_search::evaluate_with_ai(scene, snapshot, context, options, native_ai)?;
        cache.insert(key, result.clone());
        result
    };
    result.elapsed_ms = start.elapsed().as_millis() as u64;
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_ai_rng_memory_and_queued_commands_are_distinct_cache_inputs() {
        use crate::native_ai_runtime::{Action, Command};
        let (s, c, r) = crate::turn_patches::tests::fixture();
        let o = Options::default();
        let mut ai = crate::native_ai::Snapshot {
            generator: crate::draw_forecast::Generator::from_native_seed(17),
            teams: Default::default(),
            continuation_complete: true,
            warnings: vec![],
        };
        ai.teams[1].action = Some(Action {
            value: 80.,
            commands: vec![Command::Play {
                native_id: "aim_kick".into(),
                origin: [2, 3],
                target: [0, 3],
                via: None,
            }],
        });
        ai.validate().unwrap();
        let base = fingerprint(&s, &r, &c, &o, Some(&ai)).unwrap();
        assert_ne!(base, fingerprint(&s, &r, &c, &o, None).unwrap());
        let mut other = ai.clone();
        other.generator.next();
        assert_ne!(base, fingerprint(&s, &r, &c, &o, Some(&other)).unwrap());
        let mut other = ai.clone();
        other.teams[1].armed = true;
        assert_ne!(base, fingerprint(&s, &r, &c, &o, Some(&other)).unwrap());
        let mut other = ai.clone();
        other.teams[1].idea = Some("crossing".into());
        assert_ne!(base, fingerprint(&s, &r, &c, &o, Some(&other)).unwrap());
        let mut other = ai.clone();
        other.teams[1].action.as_mut().unwrap().commands[0] = Command::Play {
            native_id: "strong_kick".into(),
            origin: [2, 3],
            target: [0, 3],
            via: None,
        };
        assert_ne!(base, fingerprint(&s, &r, &c, &o, Some(&other)).unwrap());
        let encoded = serde_json::to_string(&ai).unwrap();
        let restored = serde_json::from_str::<crate::native_ai::Snapshot>(&encoded).unwrap();
        assert_eq!(base, fingerprint(&s, &r, &c, &o, Some(&restored)).unwrap());
    }
    #[test]
    fn exact_reuse_is_bounded_lru_and_returned_values_are_independent() {
        let mut c = Cache::new();
        for i in 0..4 {
            c.insert([i; 32], vec![i]);
        }
        let mut copy = c.get([0; 32]).unwrap();
        copy.push(99);
        c.insert([4; 32], vec![4]);
        assert!(c.get([1; 32]).is_none());
        assert_eq!(c.get([0; 32]), Some(vec![0]));
        assert_eq!(c.entries.len(), 4);
        c.insert([0; 32], vec![8]);
        assert_eq!(c.get([0; 32]), Some(vec![8]));
        assert_eq!(c.entries.len(), 4);
    }
    #[test]
    fn all_captured_inputs_and_search_settings_participate_in_reuse() {
        let (s, c, r) = crate::turn_patches::tests::fixture();
        let o = Options::default();
        let base = fingerprint(&s, &r, &c, &o, None).unwrap();
        assert_eq!(
            base,
            fingerprint(&s.clone(), &r.clone(), &c.clone(), &o.clone(), None).unwrap()
        );
        let mut other = s.clone();
        other.players[0].energy -= 1.;
        assert_ne!(base, fingerprint(&other, &r, &c, &o, None).unwrap());
        let mut rng = r.clone();
        rng.generator.cursor += 1;
        assert_ne!(base, fingerprint(&s, &rng, &c, &o, None).unwrap());
        let mut ctx = c.clone();
        ctx.restarts[0].turns_remaining += 1.;
        assert_ne!(base, fingerprint(&s, &r, &ctx, &o, None).unwrap());
        let mut opts = o.clone();
        opts.priority = turn_search::Priority::Energy;
        assert_ne!(base, fingerprint(&s, &r, &c, &opts, None).unwrap());
        opts = o.clone();
        opts.replay_budget += 1;
        assert_ne!(base, fingerprint(&s, &r, &c, &opts, None).unwrap());
    }
}
