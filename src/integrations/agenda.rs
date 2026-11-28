use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::AgendaCfg;

use super::{BoxFuture, IntegrationError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgendaEvent {
    pub summary: String,
    pub start: String,
    pub end: Option<String>,
    pub location: Option<String>,
}

pub trait AgendaProvider: Send + Sync {
    fn next_events(&self, days: u32) -> BoxFuture<'_, Result<Vec<AgendaEvent>, IntegrationError>>;
}

/// Agenda local : fichier `.ics` relu à chaque requête.
pub struct IcsAgendaProvider {
    path: PathBuf,
}

impl IcsAgendaProvider {
    pub fn new(path: PathBuf) -> Self {
        IcsAgendaProvider { path }
    }
}

impl AgendaProvider for IcsAgendaProvider {
    fn next_events(&self, days: u32) -> BoxFuture<'_, Result<Vec<AgendaEvent>, IntegrationError>> {
        let path = self.path.clone();
        Box::pin(async move {
            let content =
                tokio::fs::read_to_string(&path)
                    .await
                    .map_err(|source| IntegrationError::Io {
                        path: path.display().to_string(),
                        source,
                    })?;
            Ok(parse_ics(&content, now_unix(), days))
        })
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Jours depuis l'epoch pour une date civile (algorithme de H. Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Convertit une date ICS (20261128T180000Z / 20261128T180000 / 20261128) en (ISO, unix).
/// Les heures flottantes sont traitées comme UTC (pas de base de fuseaux).
fn parse_ics_dt(value: &str) -> Option<(String, u64)> {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 8 {
        return None;
    }
    let y: i64 = digits[0..4].parse().ok()?;
    let mo: i64 = digits[4..6].parse().ok()?;
    let d: i64 = digits[6..8].parse().ok()?;
    let (h, mi, s) = if digits.len() >= 14 {
        (
            digits[8..10].parse().ok()?,
            digits[10..12].parse().ok()?,
            digits[12..14].parse().ok()?,
        )
    } else {
        (0, 0, 0)
    };
    let unix = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s;
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    let (cy, cm, cd) = civil_from_days(days);
    let iso = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        cy,
        cm,
        cd,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    );
    Some((iso, unix as u64))
}

/// Parse un flux ICS : dépliage des lignes, VEVENT, filtre "à venir" (days), tri chronologique.
pub fn parse_ics(ics: &str, now: u64, within_days: u32) -> Vec<AgendaEvent> {
    let mut unfolded = String::new();
    for line in ics.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            unfolded.push_str(line.trim_start_matches([' ', '\t']));
        } else {
            if !unfolded.is_empty() {
                unfolded.push('\n');
            }
            unfolded.push_str(line.trim_end_matches('\r'));
        }
    }
    let horizon = now.saturating_add(u64::from(within_days) * 86_400);
    let mut events = Vec::new();
    let mut current: Option<HashMap<String, String>> = None;
    for line in unfolded.lines() {
        if line == "BEGIN:VEVENT" {
            current = Some(HashMap::new());
        } else if line == "END:VEVENT" {
            if let Some(props) = current.take() {
                if let Some(event) = build_event(&props, now, horizon) {
                    events.push(event);
                }
            }
        } else if let Some(props) = current.as_mut() {
            if let Some((key, value)) = line.split_once(':') {
                let key = key.split(';').next().unwrap_or(key).to_ascii_uppercase();
                props.insert(key, value.to_string());
            }
        }
    }
    events.sort_by(|a, b| a.start.cmp(&b.start));
    events
}

fn build_event(props: &HashMap<String, String>, now: u64, horizon: u64) -> Option<AgendaEvent> {
    let start = parse_ics_dt(props.get("DTSTART")?)?;
    let end = props.get("DTEND").and_then(|v| parse_ics_dt(v));
    let end_unix = end.as_ref().map(|(_, u)| *u).unwrap_or(start.1);
    if end_unix < now || start.1 > horizon {
        return None;
    }
    Some(AgendaEvent {
        summary: props
            .get("SUMMARY")
            .cloned()
            .unwrap_or_else(|| "(sans titre)".to_string()),
        start: start.0,
        end: end.map(|(iso, _)| iso),
        location: props.get("LOCATION").cloned(),
    })
}

pub fn build_agenda(cfg: &AgendaCfg) -> Option<Arc<dyn AgendaProvider>> {
    if !cfg.enabled {
        return None;
    }
    cfg.ics_path
        .as_ref()
        .map(|p| Arc::new(IcsAgendaProvider::new(PathBuf::from(p))) as Arc<dyn AgendaProvider>)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\n\
                       VERSION:2.0\n\
                       BEGIN:VEVENT\n\
                       SUMMARY:Réunion équipe\n\
                       DTSTART:20200101T090000Z\n\
                       DTEND:21000101T000000Z\n\
                       LOCATION:Bureau\n\
                       END:VEVENT\n\
                       BEGIN:VEVENT\n\
                       SUMMARY:Événement lointain\n\
                       DTSTART:20991231T230000Z\n\
                       END:VEVENT\n\
                       BEGIN:VEVENT\n\
                       SUMMARY:Événement passé\n\
                       DTSTART:20190101T100000Z\n\
                       DTEND:20190101T110000Z\n\
                       END:VEVENT\n\
                       END:VCALENDAR\n";

    #[test]
    fn parse_ics_filtre_et_trie() {
        let now = 1_800_000_000; // ~2027-01
        let events = parse_ics(ICS, now, 30);
        assert_eq!(events.len(), 1, "seul l'événement en cours est retenu");
        assert_eq!(events[0].summary, "Réunion équipe");
        assert_eq!(events[0].location.as_deref(), Some("Bureau"));
        assert_eq!(events[0].start, "2020-01-01T09:00:00Z");
        assert!(events[0].end.is_some());
    }

    #[test]
    fn parse_ics_horizon_large_inclut_le_lointain() {
        let now = 1_800_000_000;
        let events = parse_ics(ICS, now, 27000); // ~74 ans
        let summaries: Vec<&str> = events.iter().map(|e| e.summary.as_str()).collect();
        assert!(summaries.contains(&"Réunion équipe"));
        assert!(summaries.contains(&"Événement lointain"));
        assert!(!summaries.contains(&"Événement passé"));
    }

    #[test]
    fn parse_ics_dt_formats() {
        assert_eq!(
            parse_ics_dt("20261128T183000Z"),
            Some(("2026-11-28T18:30:00Z".to_string(), 1_795_890_600))
        );
        assert_eq!(
            parse_ics_dt("20261128T183000"),
            Some(("2026-11-28T18:30:00Z".to_string(), 1_795_890_600))
        );
        assert_eq!(
            parse_ics_dt("20261128"),
            Some(("2026-11-28T00:00:00Z".to_string(), 1_795_824_000))
        );
        assert!(parse_ics_dt("invalide").is_none());
    }

    #[test]
    fn parse_ics_deplie_les_lignes_longues() {
        let ics = "BEGIN:VEVENT\nSUMMARY:Titre très long replié sur\n deux lignes\nDTSTART:20200101T090000Z\nDTEND:21000101T000000Z\nEND:VEVENT\n";
        let events = parse_ics(ics, now_unix(), 30);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Titre très long replié surdeux lignes");
    }

    #[tokio::test]
    async fn ics_provider_lit_un_fichier() {
        let dir = std::env::temp_dir().join(format!("archy-test-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("agenda.ics");
        tokio::fs::write(&path, ICS).await.unwrap();
        let provider = IcsAgendaProvider::new(path.clone());
        let events = provider.next_events(30).await.expect("lecture OK");
        assert_eq!(events.len(), 1);
        tokio::fs::remove_file(&path).await.unwrap();
        let missing = provider.next_events(30).await;
        assert!(matches!(missing, Err(IntegrationError::Io { .. })));
    }
}
