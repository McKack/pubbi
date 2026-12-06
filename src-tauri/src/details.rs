//! The user's own details for forms (company, address, phone…): kept on this PC only (`~/.clauracle/details.json`), offered when
//! the AI asks to fill in a form, saved only when the user ticks "Remember" for a new answer. Never secrets: passwords, card and
//! one-time-code fields are never part of a fill (the page script leaves them out).
use crate::*;
use std::collections::BTreeMap;

/// (key, what it is called, how fields name it). Order matters: the first match wins, so narrow ones come before wide ones.
pub(crate) const KINDS: &[(&str, &str, &str, &str)] = &[
    // key, title, autocomplete tokens, words in the label/name/id
    ("given_name", "First name", "given-name", r"first.?name|given.?name|fornavn"),
    ("family_name", "Last name", "family-name", r"last.?name|surname|family.?name|etternavn"),
    ("email", "Email", "email", r"e-?mail|e-?post"),
    ("phone", "Phone", "tel tel-national", r"phone|mobile|telefon|mobil|\btlf\b"),
    ("vat", "VAT number", "", r"\bvat\b|tax.?id|\bmva\b|\btin\b"),
    ("org_number", "Organisation number", "", r"org(ani[sz]ation)?.?(number|nr|no\b)|company.?(number|reg)|registration.?(number|no)|business.?(id|number)|organisasjonsn"),
    ("company", "Company", "organization", r"company|business.?name|organi[sz]ation|\bfirma|bedrift|selskap|legal.?name"),
    ("job_title", "Job title", "organization-title", r"job.?title|\btitle\b|stilling"),
    ("address3", "Address line 3", "address-line3", r"address.?(line)?.?3"),
    ("address2", "Address line 2", "address-line2", r"address.?(line)?.?2|apartment|\bapt\b|suite|c/o"),
    ("address", "Street address", "street-address address-line1", r"address|street|adresse|gateadr"),
    ("postal_code", "Postal code", "postal-code", r"\bzip|postal|post.?code|postnummer|postnr"),
    ("city", "City", "address-level2", r"\bcity\b|\btown\b|poststed|\bby\b"),
    ("region", "State or region", "address-level1", r"\bstate\b|province|region|county|fylke"),
    ("country", "Country", "country country-name", r"country|\bland\b"),
    ("website", "Website", "url", r"web.?site|homepage|home.?page|nettside|hjemmeside|\burl\b"),
    ("username", "Username", "username", r"user.?name|brukernavn|handle"),
    ("full_name", "Full name", "name", r"full.?name|your.?name|contact.?name|\bname\b|\bnavn\b"),
];

fn file() -> std::path::PathBuf { store::home().join("details.json") }
pub(crate) fn all() -> BTreeMap<String, String> { std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn write(m: &BTreeMap<String, String>) -> R<()> { std::fs::write(file(), serde_json::to_string_pretty(m).unwrap_or_default()).map_err(|e| e.to_string()) }

/// Which detail a field asks for, from its autocomplete token first, then its label, name and id.
pub(crate) fn kind_of(label: &str, ac: &str, id: &str, ty: &str) -> Option<&'static str> {
    let ac = ac.to_lowercase();
    let tok = ac.split_whitespace().filter(|t| !["shipping", "billing", "home", "work", "mobile", "on", "off"].contains(t) && !t.starts_with("section-")).last().unwrap_or("");
    if !tok.is_empty() { if let Some(k) = KINDS.iter().find(|k| k.2.split(' ').any(|x| x == tok)) { return Some(k.0) } }
    match ty { "email" => return Some("email"), "tel" => return Some("phone"), "url" => return Some("website"), _ => {} }
    // what the user reads decides first: Apple's City field has "address" in its id, and "address" comes before "city" here
    let find = |w: &str| { let w = w.to_lowercase().replace(['_', '-'], " "); KINDS.iter().find(|k| regex::Regex::new(k.3).is_ok_and(|r| r.is_match(&w))).map(|k| k.0) };
    find(label).or_else(|| find(&format!("{label} {id}")))
}
pub(crate) fn title(key: &str) -> &'static str { KINDS.iter().find(|k| k.0 == key).map(|k| k.1).unwrap_or("") }

/// What Pubbi knows for a detail: saved by the user, else from git (name and email) or the project.
pub(crate) fn known(key: &str, saved: &BTreeMap<String, String>, p: Option<&store::Project>) -> Option<(String, &'static str)> {
    if let Some(v) = saved.get(key).filter(|v| !v.is_empty()) { return Some((v.clone(), "saved")) }
    let git = |k: &str| { let o = store::run("git", &["config", "--global", k], None, &[]); Some(o.stdout.trim().to_string()).filter(|v| o.ok && !v.is_empty()) };
    match key {
        "full_name" => git("user.name").map(|v| (v, "git")),
        "given_name" => git("user.name").and_then(|v| v.split_whitespace().next().map(String::from)).map(|v| (v, "git")),
        "family_name" => git("user.name").filter(|v| v.split_whitespace().count() > 1).and_then(|v| v.split_whitespace().last().map(String::from)).map(|v| (v, "git")),
        "email" => git("user.email").filter(|v| !v.ends_with("noreply.github.com")).map(|v| (v, "git")),
        "website" => p.and_then(|p| p.site["domain"].as_str()).filter(|d| !d.is_empty() && !d.contains(['/', ' '])).map(|d| (format!("https://{d}"), "project")),
        _ => None,
    }
}

/// The user's saved details, for Settings: [key, title, value].
#[tauri::command(async)]
pub(crate) fn details_list() -> Vec<(String, String, String)> {
    let m = all();
    m.iter().map(|(k, v)| (k.clone(), title(k).to_string(), v.clone())).collect()
}
/// Saves one (an empty value forgets it).
#[tauri::command(async)]
pub(crate) fn details_set(key: String, value: String) -> R<()> {
    if title(&key).is_empty() { return Err("unknown detail".into()) }
    let mut m = all();
    let v: String = value.trim().chars().take(300).collect();
    if v.is_empty() { m.remove(&key); } else { m.insert(key, v); }
    write(&m)
}

// ---- the fuzzy backup and what the user taught Pubbi per site ----

/// A word worth comparing: four letters or more and not a filler ("your" would meet "you" in any question).
fn word(w: &str) -> bool { w.chars().count() > 3 && !["your", "what", "will", "with", "this", "that", "here", "line"].contains(&w) }
/// The plain words of a KINDS pattern (its regex alternatives with the syntax taken out), for the fuzzy match.
fn kind_words(k: &(&str, &str, &str, &str)) -> Vec<String> {
    let mut w: Vec<String> = k.3.split('|').map(|a| a.replace("\\b", "").replace(".?", " ").replace(['(', ')', '?', '^', '$', '\\'], "").replace("s/", "s"))
        .flat_map(|a| a.split_whitespace().map(String::from).chain([a.replace(' ', "")]).collect::<Vec<_>>()).filter(|w| word(w) && w.chars().all(|c| c.is_alphabetic())).collect();
    w.extend(k.1.to_lowercase().split_whitespace().filter(|w| word(w)).map(String::from));
    w.sort(); w.dedup(); w
}
/// How alike two words are: shared letter pairs (Dice), so "Adress", "adresse" and "address" still meet.
fn alike(a: &str, b: &str) -> f32 {
    let pairs = |s: &str| { let c: Vec<char> = s.chars().collect(); c.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>() };
    let (x, mut y) = (pairs(a), pairs(b));
    if x.is_empty() || y.is_empty() { return if a == b { 1.0 } else { 0.0 } }
    let n = x.len() + y.len();
    let mut same = 0;
    for p in &x { if let Some(i) = y.iter().position(|q| q == p) { y.swap_remove(i); same += 1; } }
    // and the edit distance with swapped letters as one step ("Compnay"), whichever says more alike
    let (s, t): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; t.len() + 1]; s.len() + 1];
    for i in 0..=s.len() { d[i][0] = i; }
    for j in 0..=t.len() { d[0][j] = j; }
    for i in 1..=s.len() { for j in 1..=t.len() {
        let c = usize::from(s[i - 1] != t[j - 1]);
        d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + c);
        if i > 1 && j > 1 && s[i - 1] == t[j - 2] && s[i - 2] == t[j - 1] { d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1); }
    } }
    let edit = 1.0 - d[s.len()][t.len()] as f32 / s.len().max(t.len()) as f32;
    (2.0 * same as f32 / n as f32).max(edit)
}
/// The backup when the fixed rules find nothing: the detail whose words look most like the field's label (typos, other
/// spellings, other languages close to English), only when it's clearly alike. Never trusted alone: the user confirms it.
pub(crate) fn fuzzy_kind(label: &str, id: &str, not: &[String]) -> Option<&'static str> {
    let words: Vec<String> = format!("{label} {id}").to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| word(w)).map(String::from).collect();
    KINDS.iter().filter(|k| !not.iter().any(|n| n == k.0))
        .map(|k| (k.0, words.iter().flat_map(|w| kind_words(k).into_iter().map(move |x| alike(w, &x))).fold(0.0f32, f32::max)))
        .filter(|(_, s)| *s >= 0.72).max_by(|a, b| a.1.total_cmp(&b.1)).map(|k| k.0)
}

/// What the user said on a site: per field (label and name) or per pointer step, the answer that was right and the ones
/// that weren't. `~/.clauracle/form-memory.json`: {host: {sig: {"yes": "...", "no": ["..."]}}}. On this PC only.
fn mem_file() -> std::path::PathBuf { store::home().join("form-memory.json") }
fn mem() -> serde_json::Value { std::fs::read_to_string(mem_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({})) }
/// A field's or step's lasting name: its words, lower case, no numbers that change per visit.
pub(crate) fn sig(a: &str, b: &str) -> String {
    format!("{a} {b}").to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(80).collect()
}
/// (the answer the user confirmed, the ones they turned down) for this site and field or step.
pub(crate) fn learned(host: &str, sig: &str) -> (Option<String>, Vec<String>) {
    let m = mem();
    let e = &m[host][sig];
    (e["yes"].as_str().map(String::from), e["no"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect())
}
pub(crate) fn learn(host: &str, sig: &str, what: &str, ok: bool) {
    if host.is_empty() || sig.is_empty() || what.is_empty() { return }
    let mut m = mem();
    let e = &mut m[host][sig];
    let mut no: Vec<String> = e["no"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).filter(|x| x != what).collect();
    if ok { e["yes"] = what.into(); } else { if e["yes"] == what { e["yes"] = serde_json::Value::Null; } no.push(what.into()); no.truncate(20); }
    e["no"] = no.into();
    let _ = std::fs::write(mem_file(), serde_json::to_string_pretty(&m).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fuzzy() {
        assert_eq!(fuzzy_kind("Adresse", "", &[]), Some("address"));
        assert_eq!(fuzzy_kind("Postcode", "", &[]), Some("postal_code"));
        assert_eq!(fuzzy_kind("Compnay", "", &[]), Some("company"));
        assert_eq!(fuzzy_kind("Compnay", "", &["company".into(), "org_number".into()]), None); // turned down = never offered again
        assert_eq!(fuzzy_kind("What will you build?", "", &[]), None);
        assert_eq!(sig("Your Name *", "field_123"), "your name field");
    }
    #[test]
    fn kinds() {
        assert_eq!(kind_of("", "billing organization", "", "text"), Some("company"));
        assert_eq!(kind_of("Organisasjonsnummer", "", "", "text"), Some("org_number"));
        assert_eq!(kind_of("Company registration number", "", "", "text"), Some("org_number"));
        assert_eq!(kind_of("Business name", "", "", "text"), Some("company"));
        assert_eq!(kind_of("Address line 2", "", "", "text"), Some("address2"));
        assert_eq!(kind_of("Street", "", "", "text"), Some("address"));
        // App Store Connect's trader address: the label wins over an id that says "address"
        assert_eq!(kind_of("City", "", "addressCity", "text"), Some("city"));
        assert_eq!(kind_of("State or Province", "", "address-state", "text"), Some("region"));
        assert_eq!(kind_of("Address 3", "", "addressLine3", "text"), Some("address3"));
        assert_eq!(kind_of("Address 1", "", "addressLine1", "text"), Some("address"));
        assert_eq!(kind_of("", "", "first_name", "text"), Some("given_name"));
        assert_eq!(kind_of("Name", "", "", "text"), Some("full_name"));
        assert_eq!(kind_of("Work email", "", "", "email"), Some("email"));
        assert_eq!(kind_of("Postnummer", "", "", "text"), Some("postal_code"));
        assert_eq!(kind_of("What will you build?", "", "", "text"), None);
        for k in KINDS { assert!(regex::Regex::new(k.3).is_ok(), "{}", k.0); }
    }
}
