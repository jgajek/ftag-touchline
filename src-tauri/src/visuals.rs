//! Local game badge geometry and user-imported portraits. Game assets are read, never bundled.
use crate::{editor::Session, format::Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};
#[derive(Serialize)]
pub struct Visuals {
    pub logo: Option<String>,
    pub logo_source: String,
    pub portraits: BTreeMap<u32, String>,
}
fn data(mime: &str, b: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(b))
}
fn legacy_key(s: &Session, player: Option<u32>) -> Result<String> {
    let mut h = Sha256::new();
    let id = player.unwrap_or(s.team);
    for field in if player.is_some() {
        &["look", "birthday", "nation"][..]
    } else {
        &["logo", "country"][..]
    } {
        if let Ok(n) = s.save.field(id, field) {
            let r = &s.save.records[n as usize];
            h.update(&s.save.bytes[r.span.clone()]);
        }
    }
    Ok(format!("{:x}", h.finalize()))
}
fn key(s: &Session, player: Option<u32>) -> Result<String> {
    if let Some(id) = player {
        if !s.roster.contains(&id) {
            return Err("Select a player from the current squad".into());
        }
        return Ok(format!(
            "{:x}",
            Sha256::digest(
                format!(
                    "portrait-v2|{}|{id}",
                    s.path.display().to_string().to_lowercase()
                )
                .as_bytes()
            )
        ));
    }
    legacy_key(s, player)
}
fn location(s: &Session, player: Option<u32>) -> Result<PathBuf> {
    #[cfg(test)]
    if let Some(root) = std::env::var_os("FTAG_IMAGE_TEST_DIR") {
        return Ok(PathBuf::from(root).join(format!(
            "{}-{}.png",
            if player.is_some() { "player" } else { "club" },
            key(s, player)?
        )));
    }
    Ok(dirs::data_local_dir()
        .ok_or("Windows local data folder unavailable")?
        .join("Touchline")
        .join("images")
        .join(format!(
            "{}-{}.png",
            if player.is_some() { "player" } else { "club" },
            key(s, player)?
        )))
}

fn read_import(s: &Session, p: Option<u32>) -> Option<String> {
    let current = location(s, p).ok()?;
    let bytes = fs::read(&current).or_else(|e| {
        if p.is_some() {
            let bytes = fs::read(current.with_file_name(format!(
                "player-{}.png",
                legacy_key(s, p).unwrap_or_default()
            )))?;
            if bytes.len() <= 16 * 1024 * 1024 {
                let _ = fs::write(&current, &bytes);
            }
            Ok(bytes)
        } else {
            Err(e)
        }
    });
    bytes
        .ok()
        .filter(|b| b.len() <= 16 * 1024 * 1024)
        .map(|b| data("image/png", &b))
}
pub fn import(s: &Session, player: Option<u32>, path: &Path) -> Result<()> {
    if player.is_some_and(|id| !s.roster.contains(&id)) {
        return Err("Select a player from the current squad".into());
    }
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
        return Err("Choose an image smaller than 16 MB".into());
    }
    let b = fs::read(path).map_err(|e| e.to_string())?;
    import_data(
        s,
        player,
        b,
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tga")),
    )
}
pub fn import_bytes(s: &Session, player: Option<u32>, bytes: Vec<u8>) -> Result<()> {
    import_data(s, player, bytes, false)
}
fn import_data(s: &Session, player: Option<u32>, b: Vec<u8>, tga: bool) -> Result<()> {
    if player.is_some_and(|id| !s.roster.contains(&id)) {
        return Err("Select a player from the current squad".into());
    }
    if b.len() > 16 * 1024 * 1024 {
        return Err("Choose an image smaller than 16 MB".into());
    }
    let mut reader = image::ImageReader::new(Cursor::new(b))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if reader.format().is_none() && tga {
        reader.set_format(image::ImageFormat::Tga);
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let im = reader
        .decode()
        .map_err(|_| "Choose a valid PNG, JPEG, WebP or TGA image".to_string())?
        .thumbnail(2048, 2048);
    let out = location(s, player)?;
    fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
    im.save_with_format(out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())
}
pub fn remove(s: &Session, player: Option<u32>) -> Result<()> {
    if player.is_some_and(|id| !s.roster.contains(&id)) {
        return Err("Select a player from the current squad".into());
    }
    let p = location(s, player)?;
    if player.is_some() {
        let legacy = p.with_file_name(format!("player-{}.png", legacy_key(s, player)?));
        if legacy.exists() {
            fs::remove_file(legacy).map_err(|e| e.to_string())?;
        }
    }
    match fs::remove_file(p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
pub fn load(s: &Session) -> Visuals {
    let imported = read_import(s, None);
    let native = if imported.is_none() {
        native_badge(s).ok()
    } else {
        None
    };
    Visuals {
        logo_source: if imported.is_some() {
            "Imported club image"
        } else if native.is_some() {
            "Imported from local game assets"
        } else {
            "No compatible local badge"
        }
        .into(),
        logo: imported.or(native),
        portraits: s
            .roster
            .iter()
            .filter_map(|&id| read_import(s, Some(id)).map(|im| (id, im)))
            .collect(),
    }
}
fn game_dir() -> Option<PathBuf> {
    let mut roots = vec![];
    if let Some(p) = std::env::var_os("FTAG_GAME_DIR") {
        roots.push(PathBuf::from(p));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(p) = std::env::var_os(var) {
            roots.push(PathBuf::from(p).join("Steam/steamapps/common/Football Tactics"));
        }
    }
    if let Some(p) = super::desktop::registry_value(r"HKCU\Software\Valve\Steam", "SteamPath") {
        let steam = PathBuf::from(p);
        roots.push(steam.join("steamapps/common/Football Tactics"));
        if let Ok(vdf) = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
            for l in vdf
                .lines()
                .filter(|l| l.trim_start().starts_with("\"path\""))
            {
                if let Some(p) = l.split('"').nth(3) {
                    roots.push(
                        PathBuf::from(p.replace("\\\\", "\\"))
                            .join("steamapps/common/Football Tactics"),
                    );
                }
            }
        }
    }
    roots
        .into_iter()
        .find(|p| p.join("data/graphics/ui/team_fragment.i000").is_file())
}
struct Package {
    b: Vec<u8>,
    names: BTreeMap<String, usize>,
}
impl Package {
    fn open(p: &Path) -> Result<Self> {
        let b = fs::read(p).map_err(|e| e.to_string())?;
        let mut s = Self {
            b,
            names: BTreeMap::new(),
        };
        let count = s.u(40)? as usize;
        if count > 10000 {
            return Err("Invalid image package".into());
        }
        let names = 44 + s.u(44)? as usize;
        let base = 12 + s.u(12)? as usize;
        for i in 0..count {
            let q = names + i * 8;
            let n = s.u(q)? as usize;
            let p = q + 4 + s.u(q + 4)? as usize;
            let name = String::from_utf8(s.slice(p, n)?.to_vec()).map_err(|e| e.to_string())?;
            s.names.insert(name, base + i * 168);
        }
        Ok(s)
    }
    fn slice(&self, p: usize, n: usize) -> Result<&[u8]> {
        p.checked_add(n)
            .and_then(|e| self.b.get(p..e))
            .ok_or("Invalid asset offset".into())
    }
    fn u(&self, p: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.slice(p, 4)?.try_into().unwrap()))
    }
    fn f(&self, p: usize) -> Result<f32> {
        let f = f32::from_bits(self.u(p)?);
        if f.is_finite() {
            Ok(f)
        } else {
            Err("Invalid asset coordinate".into())
        }
    }
    fn color(&self, name: &str) -> Result<[u8; 3]> {
        let a = *self.names.get(name).ok_or("Missing game color")?;
        let mut c = [0; 3];
        for (i, v) in c.iter_mut().enumerate() {
            *v = (self.f(a + 36 + i * 4)?.clamp(0., 1.) * 255.).round() as u8;
        }
        Ok(c)
    }
    fn mesh(&self, name: &str, color: [u8; 3], offset: f32) -> Result<String> {
        let a = *self.names.get(name).ok_or("Missing badge geometry")?;
        let n = self.u(a + 124)? as usize;
        let k = self.u(a + 132)? as usize;
        if n > 100000 || k > 300000 || !k.is_multiple_of(3) {
            return Err("Unsupported badge geometry".into());
        }
        let v = a + 128 + self.u(a + 128)? as usize;
        let t = a + 136 + self.u(a + 136)? as usize;
        let mut path = String::new();
        for j in 0..k {
            let i = self.u(t + j * 4)? as usize;
            if i >= n {
                return Err("Invalid badge vertex".into());
            }
            let x = self.f(v + i * 8)? + offset;
            let y = self.f(v + i * 8 + 4)? + offset;
            path += &format!("{}{:.3},{:.3}", if j % 3 == 0 { "M" } else { "L" }, x, y);
            if j % 3 == 2 {
                path.push('Z');
            }
        }
        Ok(format!(
            "<path fill='#{:02x}{:02x}{:02x}' d='{path}'/>",
            color[0], color[1], color[2]
        ))
    }
}
fn native_badge(s: &Session) -> Result<String> {
    let mut code = s.save.string(s.save.field(s.team, "logo")?)?;
    if code.len() == 8 && code.is_ascii() {
        let c = code.as_bytes();
        let old = [0, 17, 24, 31, 48, 54, 67, 74, 83, 2];
        let pair = |v: u8| -> Result<String> {
            let i = v
                .checked_sub(b'a')
                .filter(|v| *v < 10)
                .ok_or("Invalid badge color")?;
            let n = old[i as usize];
            Ok(format!(
                "{}{}",
                (b'a' + n / 10) as char,
                (b'a' + n % 10) as char
            ))
        };
        code = format!(
            "{}{}{}{}{}{}",
            &code[..2],
            pair(c[2])?,
            pair(c[3])?,
            &code[4..6],
            pair(c[6])?,
            pair(c[7])?
        );
    }
    let c = code.as_bytes();
    if c.len() != 12 && c.len() != 14 {
        return Err("Custom badge requires image import".into());
    }
    let digits = if c.len() == 12 { 2 } else { 3 };
    let second = digits + 4;
    let id1 = std::str::from_utf8(&c[..digits])
        .map_err(|e| e.to_string())?
        .parse::<u32>()
        .map_err(|e| e.to_string())?;
    let id2 = std::str::from_utf8(&c[second..second + digits])
        .map_err(|e| e.to_string())?
        .parse::<u32>()
        .map_err(|e| e.to_string())?;
    let dir = game_dir().ok_or("Game assets not found")?;
    let shapes = Package::open(&dir.join("data/graphics/ui/team_fragment.i000"))?;
    let palette = Package::open(&dir.join("data/graphics/ui/init_team.i000"))?;
    let maps: serde_json::Value =
        serde_json::from_str(include_str!("badge-map.json")).map_err(|e| e.to_string())?;
    let mut paths = String::new();
    for (group, id, at, off) in [
        ("logo1", id1, digits, 0.),
        ("logo2", id2, second + digits, 10.),
    ] {
        let entry = maps[group]
            .as_array()
            .and_then(|a| a.iter().find(|e| e["id"].as_f64() == Some(id as f64)))
            .ok_or("Unsupported badge shape")?;
        for (layer, index) in [("c0", at), ("c1", at + 2)] {
            let a = c[index]
                .checked_sub(b'a')
                .filter(|v| *v < 10)
                .ok_or("Invalid badge color")?;
            let b = c[index + 1]
                .checked_sub(b'a')
                .filter(|v| *v < 10)
                .ok_or("Invalid badge color")?;
            let color = palette.color(&format!("color{a}.{b}"))?;
            paths += &shapes.mesh(entry[layer].as_str().ok_or("Missing layer")?, color, off)?;
        }
    }
    Ok(data(
        "image/svg+xml",
        format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 80 80'>{paths}</svg>")
            .as_bytes(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_badge_image_import_and_identity() -> Result<()> {
        let Some(folder) = std::env::var_os("FTAG_TEST_SAVES") else {
            return Ok(());
        };
        let s = Session::open(PathBuf::from(folder).join("dlc3_single_1"))?;
        let original = Sha256::digest(&s.save.bytes);
        let badge = native_badge(&s)?;
        let svg =
            String::from_utf8(STANDARD.decode(badge.split_once(',').unwrap().1).unwrap()).unwrap();
        assert_eq!(svg.matches("<path ").count(), 4);
        assert!(!svg.contains("NaN"));
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/visual-tests");
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        std::env::set_var("FTAG_IMAGE_TEST_DIR", &root);
        let fixture = root.join("fixture.png");
        image::RgbaImage::from_pixel(32, 48, image::Rgba([22, 43, 64, 255]))
            .save(&fixture)
            .map_err(|e| e.to_string())?;
        let player = s.roster[0];
        import(&s, Some(player), &fixture)?;
        assert!(load(&s).portraits[&player].starts_with("data:image/png;base64,"));
        assert!(import(&s, Some(u32::MAX), &fixture).is_err());
        let invalid = root.join("invalid.png");
        fs::write(&invalid, b"not an image").map_err(|e| e.to_string())?;
        assert!(import(&s, Some(player), &invalid).is_err());
        let oversized = root.join("oversized.png");
        fs::File::create(&oversized)
            .and_then(|f| f.set_len(16 * 1024 * 1024 + 1))
            .map_err(|e| e.to_string())?;
        assert!(import(&s, Some(player), &oversized).is_err());
        let mut skills = s.snapshot()?.players[0].skills.clone();
        skills[s.player(player)?.skill_offset].id = "skill_reaction".into();
        skills[s.player(player)?.skill_offset].level = 1.;
        skills[s.player(player)?.skill_offset].progress = None;
        let edits:crate::editor::Edits=serde_json::from_value(serde_json::json!({"players":[{"id":player,"fields":{"name":"Portrait identity test"},"skills":skills}]})).unwrap();
        let bytes = s.edited(&edits)?.0;
        let edited = Session::from_bytes(s.path.clone(), bytes)?;
        assert_eq!(key(&s, Some(player))?, key(&edited, Some(player))?);
        assert!(load(&edited).portraits.contains_key(&player));
        assert_eq!(
            edited.snapshot()?.players[0].skills[s.player(player)?.skill_offset].id,
            "skill_reaction"
        );
        remove(&s, Some(player))?;
        assert!(load(&s).portraits.is_empty());
        assert_eq!(
            original,
            Sha256::digest(fs::read(&s.path).map_err(|e| e.to_string())?)
        );
        for p in [fixture, invalid, oversized] {
            fs::remove_file(p).map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_dir(root);
        std::env::remove_var("FTAG_IMAGE_TEST_DIR");
        Ok(())
    }
    #[test]
    fn invalid_mesh_reference_is_rejected() {
        let p = Package {
            b: vec![0; 200],
            names: BTreeMap::from([("broken".into(), 100)]),
        };
        assert!(p.mesh("missing", [255; 3], 0.).is_err());
        assert!(p.mesh("broken", [255; 3], 0.).is_err());
    }
}
