//! Source-derived manager dispatch policy, bound to the installed archive.
use sha2::{Digest, Sha256};
use std::path::Path;
#[derive(serde::Deserialize)]
struct Policy {
    archive_sha256: String,
    emitted_penalty_mode: String,
    tested_penalty_mode: String,
    penalty_dispatch: bool,
}
fn policy() -> Policy {
    serde_json::from_str(include_str!("../data/manager-dispatch.json")).unwrap()
}
pub(crate) fn for_hash(hash: &str) -> Option<bool> {
    let p = policy();
    (hash == p.archive_sha256
        && p.penalty_dispatch == (p.emitted_penalty_mode == p.tested_penalty_mode))
        .then_some(p.penalty_dispatch)
}
pub(crate) fn for_archive(path: &Path) -> Option<bool> {
    for_hash(&archive_hash(path)?)
}
fn archive_hash(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let hash = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Some(hash)
}
// November 24 archive: all 23 AI scripts and the audited match scripts are
// byte-identical. Changes affect hotseat cup advancement, transfer offers and
// career presentation. Do not extend transfer compatibility with this hash.
fn match_for_hash(hash:&str)->Option<bool> {
    if hash=="69822c7d1af46e37bd6200a00f861d9886ab4431f959492096fd00c5fabe96dd" {
        Some(false)
    } else {for_hash(hash)}
}
pub(crate) fn match_for_archive(path:&Path)->Option<bool> {
    match_for_hash(&archive_hash(path)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_source_audited_archive_enables_a_known_penalty_policy() {
        let p = policy();
        assert_ne!(p.emitted_penalty_mode, p.tested_penalty_mode);
        assert_eq!(for_hash(&p.archive_sha256), Some(false));
        assert_eq!(for_hash(&"0".repeat(64)), None);
        assert_eq!(
            for_archive(Path::new("this-archive-does-not-exist.c000")),
            None
        );
    }
    #[test]
    fn updated_archive_restores_match_ai_without_certifying_changed_transfer_rules() {
        let hash="69822c7d1af46e37bd6200a00f861d9886ab4431f959492096fd00c5fabe96dd";
        assert_eq!(match_for_hash(hash),Some(false));
        assert_eq!(for_hash(hash),None);
        assert_eq!(match_for_hash(&policy().archive_sha256),Some(false));
        assert_eq!(match_for_hash(&"0".repeat(64)),None);
    }
}
