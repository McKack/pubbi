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
    let words = format!("{label} {id}").to_lowercase().replace(['_', '-'], " ");
    KINDS.iter().find(|k| regex::Regex::new(k.3).is_ok_and(|r| r.is_match(&words))).map(|k| k.0)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds() {
        assert_eq!(kind_of("", "billing organization", "", "text"), Some("company"));
        assert_eq!(kind_of("Organisasjonsnummer", "", "", "text"), Some("org_number"));
        assert_eq!(kind_of("Company registration number", "", "", "text"), Some("org_number"));
        assert_eq!(kind_of("Business name", "", "", "text"), Some("company"));
        assert_eq!(kind_of("Address line 2", "", "", "text"), Some("address2"));
        assert_eq!(kind_of("Street", "", "", "text"), Some("address"));
        assert_eq!(kind_of("", "", "first_name", "text"), Some("given_name"));
        assert_eq!(kind_of("Name", "", "", "text"), Some("full_name"));
        assert_eq!(kind_of("Work email", "", "", "email"), Some("email"));
        assert_eq!(kind_of("Postnummer", "", "", "text"), Some("postal_code"));
        assert_eq!(kind_of("What will you build?", "", "", "text"), None);
        for k in KINDS { assert!(regex::Regex::new(k.3).is_ok(), "{}", k.0); }
    }
}
