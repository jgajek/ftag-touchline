//! Public roster reads. No save data is transmitted; providers receive only club identifiers.
use crate::format::Result;
use std::process::Command;
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub fn download(url: &str, limit: usize) -> Result<Vec<u8>> {
    let host = url
        .strip_prefix("https://")
        .and_then(|s| s.split('/').next())
        .ok_or("Only HTTPS roster sources are supported")?;
    if ![
        "en.wikipedia.org",
        "pl-pl.soccerwiki.org",
        "cdn.soccerwiki.org",
        "site.api.espn.com",
        "bs.poloniabytom.com.pl",
        "a.espncdn.com",
        "upload.wikimedia.org",
        "cdn.sportigio.com",
    ]
    .contains(&host)
    {
        return Err("This roster/image host is not supported".into());
    }
    let mut command = Command::new("curl.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-redirs",
            "3",
            "--retry",
            "2",
            "--retry-delay",
            "1",
            "--retry-max-time",
            "12",
            "--max-time",
            "25",
            "--connect-timeout",
            "8",
            "--max-filesize",
            &limit.to_string(),
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--user-agent",
            "Touchline/0.7 (local roster import)",
            "--url",
            url,
        ])
        .output()
        .map_err(|_| {
            "Windows curl is unavailable. Import a local roster file instead.".to_string()
        })?;
    if !output.status.success() {
        return Err("The roster source could not be reached. Check your connection or import a local roster file.".into());
    }
    if output.stdout.len() > limit {
        return Err("Roster response exceeds the size limit".into());
    }
    Ok(output.stdout)
}
pub fn fetch(source: &str, key: &str, league: &str) -> Result<serde_json::Value> {
    if key.len() > 6000
        || league.len() > 24
        || !league
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.')
    {
        return Err("Invalid roster lookup".into());
    }
    let country = |value: &str| value.len() == 3 && value.bytes().all(|c| c.is_ascii_uppercase());
    let club_id = |value: &str| {
        !value.is_empty() && value.len() <= 10 && value.bytes().all(|c| c.is_ascii_digit())
    };
    let url=match source {
        "soccer_country" if country(key)=>format!("https://pl-pl.soccerwiki.org/country.php?countryId={key}"),
        "soccer_clubs" => {
            let (code,offset)=key.split_once(':').ok_or("Invalid Soccer Wiki country page")?;
            let offset=offset.parse::<u32>().map_err(|_|"Invalid Soccer Wiki page")?;
            if !country(code) || offset>5000 || offset%50!=0 {return Err("Invalid Soccer Wiki country page".into());}
            format!("https://pl-pl.soccerwiki.org/country.php?countryId={code}&action=clubs&offset={offset}")
        },
        "soccer_squad" if club_id(key)=>format!("https://pl-pl.soccerwiki.org/squad.php?clubid={key}"),
        "wikipedia"=>format!("https://en.wikipedia.org/w/api.php?action=parse&prop=text%7Cdisplaytitle%7Crevid&format=json&redirects=1&page={}",encode(key)),
        "wiki_details"=>format!("https://en.wikipedia.org/w/api.php?action=query&prop=revisions%7Cpageimages&rvprop=content&rvslots=main&piprop=thumbnail&pithumbsize=512&format=json&redirects=1&titles={}",encode(key)),
        "espn_teams"=>format!("https://site.api.espn.com/apis/site/v2/sports/soccer/{league}/teams?limit=200"),
        "espn_roster" if !key.is_empty() && key.bytes().all(|b|b.is_ascii_digit())=>format!("https://site.api.espn.com/apis/site/v2/sports/soccer/{league}/teams/{key}/roster"),
        _=>return Err("Unknown roster provider".into())
    };
    let bytes = download(&url, 4 * 1024 * 1024)?;
    let data = if source.starts_with("soccer_") {
        serde_json::json!({"html":String::from_utf8(bytes).map_err(|_|"Roster text encoding is unsupported")?})
    } else {
        serde_json::from_slice(&bytes)
            .map_err(|_| "Roster source returned an unsupported response")?
    };
    Ok(serde_json::json!({"url":url,"data":data}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_public_sources() {
        assert!(download("file:///C:/test", 100).is_err());
        assert!(download("https://localhost/private", 100).is_err());
        assert!(download("https://a.espncdn.com@evil.example/x", 100).is_err());
        assert!(download("https://pl-pl.soccerwiki.org@evil.example/x", 100).is_err());
        assert!(fetch("soccer_squad", "163&url=evil", "").is_err());
        assert!(fetch("soccer_clubs", "POL:-1", "").is_err());
        assert!(fetch("soccer_country", "POL/../private", "").is_err());
        assert_eq!(encode("Łódź /"), "%C5%81%C3%B3d%C5%BA%20%2F");
    }
    #[test]
    fn live_portrait_import_stays_local_and_survives_birthdate_changes() {
        if std::env::var("FTAG_TEST_NETWORK").as_deref() != Ok("1") {
            return;
        }
        let root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/roster-image-test");
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("FTAG_IMAGE_TEST_DIR", &root);
        let folder = std::env::var_os("FTAG_TEST_SAVES").unwrap();
        let session =
            crate::editor::Session::open(std::path::PathBuf::from(folder).join("dlc3_single_1"))
                .unwrap();
        let bytes = download(
            "https://bs.poloniabytom.com.pl/wp-content/uploads/2026/08/Banasik-400x400.jpg",
            16 * 1024 * 1024,
        )
        .unwrap();
        let player = session.roster[0];
        crate::visuals::import_bytes(&session, Some(player), bytes).unwrap();
        let edits:crate::editor::Edits=serde_json::from_value(serde_json::json!({"players":[{"id":player,"fields":{"birthday":60,"age":28,"name":"Wojciech Banasik"}}]})).unwrap();
        let updated = crate::editor::Session::from_bytes(
            session.path.clone(),
            session.edited(&edits).unwrap().0,
        )
        .unwrap();
        assert!(
            crate::visuals::load(&updated).portraits[&player].starts_with("data:image/png;base64,")
        );
        crate::visuals::remove(&updated, Some(player)).unwrap();
        std::env::remove_var("FTAG_IMAGE_TEST_DIR");
        std::fs::remove_dir(root).unwrap();
    }
}
