//! Destination overrides: a watched folder's categories can be filed into other folders (sorter.json).
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub enum Edit {
    Add(String),
    Remove(String),
    SetDest { folder: String, category: String, dest: String },
    ClearDest { folder: String, category: String },
    SetWait(u64),
    SetRename(bool),
    AddRule { pattern: String, folder: String },
    RemoveRule(String),
}

/// A user's own rule: files whose name matches `pattern` go to `folder`, inside the watched folder.
#[derive(Debug, PartialEq)]
pub struct Rule {
    pub pattern: String,
    pub folder: String,
}

/// A destination relative to the watched folder, tidied. None if it is empty or could leave the folder.
fn relative_folder(folder: &str) -> Option<String> {
    let folder = folder.trim().trim_end_matches('/');
    let inside = !folder.is_empty() && folder.split('/').all(|part| !matches!(part.trim(), "" | "." | ".."));
    inside.then(|| folder.to_string())
}

/// sorter.json can be edited by hand, so each rule is checked again as it is read.
pub fn rules(doc: &Value) -> Vec<Rule> {
    doc["rules"].as_array().into_iter().flatten()
        .filter_map(|r| Some(Rule { pattern: r["pattern"].as_str()?.to_string(), folder: relative_folder(r["folder"].as_str()?)? }))
        .collect()
}

/// The site a `from:site` rule names, tidied: lower case, without a scheme, `www.` or path. None if it is not a host name.
fn rule_site(pattern: &str) -> Option<String> {
    let rest = pattern.trim().to_lowercase().strip_prefix("from:")?.trim().to_string();
    let rest = rest.split_once("://").map_or(rest.as_str(), |(_, after)| after);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    let valid = !host.is_empty() && host.split('.').all(|label| !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    valid.then(|| host.to_string())
}

/// Sites a downloaded file came from: every link in its Where-from attribute (a browser records the file's link and the page's).
/// Browsers write the attribute as a binary plist and Rays as XML, so `plutil` reads both. Empty when there is none.
fn sites_of(path: &Path) -> Vec<String> {
    let Ok(hex) = Command::new("/usr/bin/xattr").args(["-px", "com.apple.metadata:kMDItemWhereFroms"]).arg(path).output() else { return Vec::new() };
    if !hex.status.success() {
        return Vec::new();
    }
    let digits: Vec<u8> = hex.stdout.iter().copied().filter(u8::is_ascii_hexdigit).collect();
    let bytes: Vec<u8> = digits.as_chunks::<2>().0.iter().filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()).collect();
    let Ok(mut child) = Command::new("/usr/bin/plutil").args(["-convert", "json", "-o", "-", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return Vec::new() };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&bytes);
    }
    let Ok(out) = child.wait_with_output() else { return Vec::new() };
    let links: Vec<String> = serde_json::from_slice(&out.stdout).unwrap_or_default();
    links.iter().filter_map(|link| host_of(link)).collect()
}

fn host_of(link: &str) -> Option<String> {
    let after = link.split_once("://")?.1;
    let authority = after.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(host, |(h, _)| h);
    (!host.is_empty()).then(|| host.to_lowercase())
}

/// The site itself or any of its sub-domains, never a name that merely ends with the same letters.
fn on_site(host: &str, site: &str) -> bool {
    host == site || host.strip_suffix(site).is_some_and(|front| front.ends_with('.'))
}

/// `*` matches any run of characters; case is ignored.
fn glob(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    let mut parts = pattern.split('*');
    let Some(mut rest) = name.strip_prefix(parts.next().unwrap_or_default()) else { return false };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else { return rest.is_empty() };
    for part in parts {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

/// Whether the model may give files new names from their content (on unless turned off).
pub fn rename_files(doc: &Value) -> bool {
    doc["rename_files"].as_bool().unwrap_or(true)
}

/// How long a watch run waits before sorting, so a new file has time to finish arriving.
pub const DEFAULT_WAIT_SECS: u64 = 10;
pub const MAX_WAIT_SECS: u64 = 3600;

pub fn wait_secs(doc: &Value) -> u64 {
    doc["wait_seconds"].as_u64().unwrap_or(DEFAULT_WAIT_SECS).min(MAX_WAIT_SECS)
}

/// A missing file means no overrides. An unreadable or invalid file is an error, so an edit never overwrites it.
pub fn load(path: &Path) -> Result<Value, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({"folders": []})),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if !doc["folders"].is_array() {
        return Err(format!("{}: expected a \"folders\" array", path.display()));
    }
    Ok(doc)
}

/// Writes to a temp file first so a crash never leaves a half-written sorter.json.
pub fn save(path: &Path, doc: &Value) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn find(folders: &[Value], path: &str) -> Option<usize> {
    folders.iter().position(|f| f["path"].as_str() == Some(path))
}

pub fn apply(doc: &mut Value, edit: &Edit) -> Result<(), String> {
    match edit {
        Edit::SetWait(secs) => {
            doc["wait_seconds"] = json!((*secs).min(MAX_WAIT_SECS));
            return Ok(());
        }
        Edit::SetRename(on) => {
            doc["rename_files"] = json!(on);
            return Ok(());
        }
        Edit::AddRule { pattern, folder } => {
            let mut pattern = pattern.trim().to_string();
            if pattern.is_empty() {
                return Err("a rule needs a file name pattern".into());
            }
            if pattern.to_lowercase().starts_with("from:") {
                let site = rule_site(&pattern).ok_or("a from: rule needs a site, like from:github.com")?;
                pattern = format!("from:{site}");
            }
            let pattern = pattern.as_str();
            let folder = relative_folder(folder).ok_or("a rule's folder must be a name inside the watched folder, like Work/Billing")?;
            let mut list = without_rule(doc, pattern);
            list.push(json!({"pattern": pattern, "folder": folder}));
            doc["rules"] = json!(list);
            return Ok(());
        }
        Edit::RemoveRule(pattern) => {
            doc["rules"] = json!(without_rule(doc, pattern));
            return Ok(());
        }
        _ => {}
    }
    let folders = doc["folders"].as_array_mut().ok_or("no folders array")?;
    match edit {
        Edit::Add(p) => {
            if find(folders, p).is_none() {
                folders.push(json!({"path": p, "destinations": {}}));
            }
        }
        Edit::Remove(p) => folders.retain(|f| f["path"].as_str() != Some(p.as_str())),
        Edit::SetDest { folder, category, dest } => {
            let i = match find(folders, folder) {
                Some(i) => i,
                None => {
                    folders.push(json!({"path": folder, "destinations": {}}));
                    folders.len() - 1
                }
            };
            let dests = &mut folders[i]["destinations"];
            if !dests.is_object() {
                *dests = json!({});
            }
            dests[category.as_str()] = json!(dest);
        }
        Edit::SetWait(_) | Edit::SetRename(_) | Edit::AddRule { .. } | Edit::RemoveRule(_) => unreachable!("handled above"),
        Edit::ClearDest { folder, category } => {
            if let Some(i) = find(folders, folder)
                && let Some(dests) = folders[i]["destinations"].as_object_mut()
            {
                dests.remove(category.as_str());
            }
        }
    }
    Ok(())
}

fn without_rule(doc: &Value, pattern: &str) -> Vec<Value> {
    doc["rules"].as_array().into_iter().flatten().filter(|r| r["pattern"].as_str() != Some(pattern)).cloned().collect()
}

pub fn edit_file(path: &Path, edit: &Edit) -> Result<(), String> {
    let mut doc = load(path)?;
    apply(&mut doc, edit)?;
    save(path, &doc)
}

/// Where each category of one watched folder lands. Categories without an override stay under the folder.
pub struct Layout {
    pub root: PathBuf,
    dests: HashMap<String, PathBuf>,
    rules: Vec<Rule>,
}

impl Layout {
    pub fn new(root: &Path, doc: &Value) -> Self {
        let root_key = root.to_string_lossy().into_owned();
        let dests = doc["folders"].as_array().into_iter().flatten()
            .find(|f| f["path"].as_str() == Some(root_key.as_str()))
            .and_then(|f| f["destinations"].as_object())
            .into_iter()
            .flatten()
            .filter_map(|(cat, dest)| {
                let dest = PathBuf::from(dest.as_str()?);
                // Duplicates always stays in the watched folder.
                (cat.as_str() != crate::ARCHIVE && dest.is_absolute()).then(|| (cat.clone(), dest))
            })
            .collect();
        Layout { root: root.to_path_buf(), dests, rules: rules(doc) }
    }

    /// Category and subfolder from the first of the user's rules that matches the file name or the site it came from.
    /// The Where-from attribute is read only when a `from:` rule exists.
    pub fn user_rule(&self, path: &Path) -> Option<(String, String)> {
        let name = path.file_name()?.to_string_lossy();
        let mut sites: Option<Vec<String>> = None;
        let rule = self.rules.iter().find(|r| match rule_site(&r.pattern) {
            Some(site) => sites.get_or_insert_with(|| sites_of(path)).iter().any(|host| on_site(host, &site)),
            None => glob(&r.pattern, &name),
        })?;
        let (cat, sub) = rule.folder.split_once('/').unwrap_or((&rule.folder, ""));
        Some((cat.to_string(), sub.to_string()))
    }

    pub fn cat_dir(&self, cat: &str) -> PathBuf {
        self.dests.get(cat).cloned().unwrap_or_else(|| self.root.join(cat))
    }

    pub fn is_external(&self, cat: &str) -> bool {
        self.dests.contains_key(cat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_rules_match_names_with_stars_and_stay_inside_the_folder() {
        let mut doc = json!({"folders": []});
        let add = |p: &str, f: &str| Edit::AddRule { pattern: p.into(), folder: f.into() };
        apply(&mut doc, &add("SSFB_BILL_*.csv", "Work/Old")).unwrap();
        apply(&mut doc, &add("SSFB_BILL_*.csv", "Work/Billing/")).unwrap();
        let layout = Layout::new(Path::new("/d"), &doc);
        assert_eq!(layout.user_rule(Path::new("/d/ssfb_bill_2026.CSV")), Some(("Work".into(), "Billing".into())));
        assert_eq!(layout.user_rule(Path::new("/d/SSFB_BILL_2026.csv.bak")), None);
        for bad in ["", "/etc", "../x", "Work/../..", "."] {
            assert!(apply(&mut doc, &add("*", bad)).is_err(), "{bad}");
        }
        assert!(apply(&mut doc, &add(" ", "Work")).is_err());
        apply(&mut doc, &Edit::RemoveRule("SSFB_BILL_*.csv".into())).unwrap();
        assert_eq!(rules(&doc), vec![]);
        assert!(glob("a*b*c", "aXbYbZc") && !glob("a*a", "a") && glob("*", ""));
    }

    /// A file whose Where-from holds `links`, written as a binary plist the way a browser does.
    fn downloaded_from(dir: &Path, name: &str, links: &[&str]) -> PathBuf {
        let file = dir.join(name);
        fs::write(&file, b"x").unwrap();
        let items: String = links.iter().map(|l| format!("<string>{l}</string>")).collect();
        let xml = dir.join(format!("{name}.xml"));
        fs::write(&xml, format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><array>{items}</array></plist>")).unwrap();
        assert!(Command::new("/usr/bin/plutil").args(["-convert", "binary1"]).arg(&xml).status().unwrap().success());
        let hex: String = fs::read(&xml).unwrap().iter().map(|b| format!("{b:02x}")).collect();
        assert!(Command::new("/usr/bin/xattr").args(["-wx", "com.apple.metadata:kMDItemWhereFroms", &hex]).arg(&file).status().unwrap().success());
        file
    }

    #[test]
    fn from_rules_match_the_site_or_its_subdomains_in_either_link_of_a_browser_download() {
        let dir = tmp("from");
        let mut doc = json!({"folders": []});
        let add = |p: &str, f: &str| Edit::AddRule { pattern: p.into(), folder: f.into() };
        apply(&mut doc, &add("From: https://www.GitHub.com/some/page", "Dev/Github")).unwrap();
        assert_eq!(rules(&doc)[0].pattern, "from:github.com");
        for bad in ["from:", "from:///", "from:bad host", "from:a..b"] {
            assert!(apply(&mut doc, &add(bad, "Dev")).is_err(), "{bad}");
        }
        let layout = Layout::new(Path::new("/d"), &doc);
        let dev = Some(("Dev".to_string(), "Github".to_string()));
        let asset = downloaded_from(&dir, "a.zip", &["https://objects.githubusercontent.com/a.zip", "https://github.com/o/r/releases"]);
        assert_eq!(layout.user_rule(&asset), dev);
        let api = downloaded_from(&dir, "b.json", &["https://api.github.com/x"]);
        assert_eq!(layout.user_rule(&api), dev);
        let fake = downloaded_from(&dir, "c.zip", &["https://evilgithub.com/c.zip"]);
        assert_eq!(layout.user_rule(&fake), None);
        let none = dir.join("d.zip");
        fs::write(&none, b"x").unwrap();
        assert_eq!(layout.user_rule(&none), None);
        let _ = fs::remove_dir_all(&dir);
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sorter-config-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn edits_round_trip_through_file() {
        let path = tmp("roundtrip").join("sorter.json");
        assert_eq!(load(&path).unwrap(), json!({"folders": []}));
        edit_file(&path, &Edit::Add("/a".into())).unwrap();
        edit_file(&path, &Edit::SetDest { folder: "/a".into(), category: "Work".into(), dest: "/b/Work".into() }).unwrap();
        edit_file(&path, &Edit::Add("/c".into())).unwrap();
        edit_file(&path, &Edit::Remove("/c".into())).unwrap();
        assert_eq!(load(&path).unwrap(), json!({"folders": [{"path": "/a", "destinations": {"Work": "/b/Work"}}]}));
        edit_file(&path, &Edit::ClearDest { folder: "/a".into(), category: "Work".into() }).unwrap();
        assert_eq!(load(&path).unwrap()["folders"][0]["destinations"], json!({}));
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn invalid_file_is_reported_and_not_overwritten() {
        let path = tmp("invalid").join("sorter.json");
        fs::write(&path, "{not json").unwrap();
        assert!(edit_file(&path, &Edit::Add("/x".into())).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{not json");
    }

    #[test]
    fn layout_maps_categories_to_destinations() {
        let doc = json!({"folders": [{"path": "/u/Downloads", "destinations": {
            "Work": "/u/Documents/Work", "Duplicates": "/nope", "Media": "relative"}}]});
        let l = Layout::new(Path::new("/u/Downloads"), &doc);
        assert_eq!(l.cat_dir("Work"), PathBuf::from("/u/Documents/Work"));
        assert!(l.is_external("Work"));
        assert_eq!(l.cat_dir("Images"), PathBuf::from("/u/Downloads/Images"));
        assert_eq!(l.cat_dir("Media"), PathBuf::from("/u/Downloads/Media"));
        assert!(!l.is_external("Duplicates"));
        let other = Layout::new(Path::new("/elsewhere"), &doc);
        assert_eq!(other.cat_dir("Work"), PathBuf::from("/elsewhere/Work"));
    }

    #[test]
    fn wait_defaults_round_trips_and_caps() {
        let mut doc = json!({"folders": []});
        assert_eq!(wait_secs(&doc), DEFAULT_WAIT_SECS);
        apply(&mut doc, &Edit::SetWait(300)).unwrap();
        assert_eq!(wait_secs(&doc), 300);
        apply(&mut doc, &Edit::SetWait(99_999)).unwrap();
        assert_eq!(wait_secs(&doc), MAX_WAIT_SECS);
        assert!(doc["folders"].is_array());
    }

    #[test]
    fn rename_defaults_on_and_round_trips() {
        let mut doc = json!({"folders": []});
        assert!(rename_files(&doc));
        apply(&mut doc, &Edit::SetRename(false)).unwrap();
        assert!(!rename_files(&doc));
        apply(&mut doc, &Edit::SetRename(true)).unwrap();
        assert!(rename_files(&doc));
    }
}
