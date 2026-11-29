//! TOML interne (std uniquement) — remplace la crate toml + serde.
//! Sous-ensemble suffisant pour la configuration d'Archy : commentaires (#),
//! sections `[a.b]`, tableaux de tables `[[a.b]]`, clés `k = v` avec
//! chaînes ("..." avec échappements de base), entiers, flottants, booléens.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Toml {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Table(Vec<(String, Toml)>),
    Array(Vec<Toml>),
}

impl Toml {
    /// Accès par chemin pointé : `get("integrations.weather.enabled")`.
    pub fn get(&self, path: &str) -> Option<&Toml> {
        let mut current = self;
        for part in path.split('.') {
            match current {
                Toml::Table(entries) => {
                    current = &entries.iter().find(|(k, _)| k == part)?.1;
                }
                _ => return None,
            }
        }
        Some(current)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Toml::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Toml::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            Toml::Float(f) => Some(*f),
            Toml::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Toml::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&[(String, Toml)]> {
        match self {
            Toml::Table(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Toml]> {
        match self {
            Toml::Array(a) => Some(a),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TomlError {
    pub message: String,
    pub line: usize,
}

impl fmt::Display for TomlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TOML invalide (ligne {}): {}", self.line, self.message)
    }
}

impl std::error::Error for TomlError {}

pub fn parse(input: &str) -> Result<Toml, TomlError> {
    let mut root: Vec<(String, Toml)> = Vec::new();
    let mut current_path: Vec<String> = Vec::new();

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line).trim().to_string();
        if line.is_empty() {
            continue;
        }
        if let Some(inner) = line.strip_prefix("[[").and_then(|l| l.strip_suffix("]]")) {
            let path: Vec<String> = split_path(inner.trim(), line_no)?;
            // crée le tableau si besoin, pousse une table vide
            ensure_array(&mut root, &path, line_no)?;
            let table = Toml::Table(Vec::new());
            push_to_array(&mut root, &path, table, line_no)?;
            current_path = path.clone();
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let path: Vec<String> = split_path(inner.trim(), line_no)?;
            ensure_table(&mut root, &path, line_no)?;
            current_path = path;
            continue;
        }
        // key = value
        let (key, value_str) = line.split_once('=').ok_or_else(|| TomlError {
            message: "'=' attendu".into(),
            line: line_no,
        })?;
        let key = key.trim().to_string();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(TomlError {
                message: format!("clé invalide '{key}'"),
                line: line_no,
            });
        }
        let value = parse_value(value_str.trim(), line_no)?;
        let mut full_path = current_path.clone();
        full_path.push(key);
        set_value(&mut root, &full_path, value, line_no)?;
    }
    Ok(Toml::Table(root))
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_string = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' if !in_string => in_string = true,
            b'"' if in_string => {
                // ignore les échappés
                if i == 0 || bytes[i - 1] != b'\\' {
                    in_string = false;
                }
            }
            b'#' if !in_string => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

fn split_path(path: &str, line: usize) -> Result<Vec<String>, TomlError> {
    let parts: Vec<String> = path
        .split('.')
        .map(|p| p.trim().trim_matches('"').to_string())
        .collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err(TomlError {
            message: format!("chemin de section invalide '{path}'"),
            line,
        });
    }
    Ok(parts)
}

fn parse_value(text: &str, line: usize) -> Result<Toml, TomlError> {
    let err = |m: &str| TomlError {
        message: m.to_string(),
        line,
    };
    if let Some(s) = text.strip_prefix('"') {
        let inner = s
            .strip_suffix('"')
            .ok_or_else(|| err("chaîne non terminée"))?;
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => return Err(err(&format!("échappement \\{other} non supporté"))),
                    None => return Err(err("échappement incomplet")),
                }
            } else {
                out.push(c);
            }
        }
        return Ok(Toml::Str(out));
    }
    match text {
        "true" => return Ok(Toml::Bool(true)),
        "false" => return Ok(Toml::Bool(false)),
        _ => {}
    }
    if let Ok(i) = text.parse::<i64>() {
        return Ok(Toml::Int(i));
    }
    if let Ok(f) = text.parse::<f64>() {
        return Ok(Toml::Float(f));
    }
    Err(err(&format!("valeur non supportée: '{text}'")))
}

fn table_mut<'a>(
    root: &'a mut Vec<(String, Toml)>,
    path: &[String],
    line: usize,
) -> Result<&'a mut Vec<(String, Toml)>, TomlError> {
    let mut current = root;
    for (i, part) in path.iter().enumerate() {
        let idx = current
            .iter()
            .position(|(k, _)| k == part)
            .ok_or_else(|| TomlError {
                message: format!("section manquante '{}'", path[..=i].join(".")),
                line,
            })?;
        match &mut current[idx].1 {
            Toml::Table(t) => current = t,
            _ => {
                return Err(TomlError {
                    message: format!("'{}' n'est pas une table", path[..=i].join(".")),
                    line,
                })
            }
        }
    }
    Ok(current)
}

fn ensure_table(
    root: &mut Vec<(String, Toml)>,
    path: &[String],
    line: usize,
) -> Result<(), TomlError> {
    let mut current = root;
    for part in path {
        let idx = match current.iter().position(|(k, _)| k == part) {
            Some(i) => i,
            None => {
                current.push((part.clone(), Toml::Table(Vec::new())));
                current.len() - 1
            }
        };
        match &mut current[idx].1 {
            Toml::Table(t) => current = t,
            _ => {
                return Err(TomlError {
                    message: format!("'{part}' existe déjà et n'est pas une table"),
                    line,
                })
            }
        }
    }
    Ok(())
}

fn ensure_array(
    root: &mut Vec<(String, Toml)>,
    path: &[String],
    line: usize,
) -> Result<(), TomlError> {
    // s'assure que le dernier segment existe comme Array
    let (last, parents) = path.split_last().expect("chemin non vide");
    ensure_table(root, parents, line)?;
    let parent = table_mut(root, parents, line)?;
    match parent.iter().position(|(k, _)| k == last) {
        Some(i) => match &parent[i].1 {
            Toml::Array(_) => Ok(()),
            _ => Err(TomlError {
                message: format!("'{last}' n'est pas un tableau de tables"),
                line,
            }),
        },
        None => {
            parent.push((last.clone(), Toml::Array(Vec::new())));
            Ok(())
        }
    }
}

fn push_to_array(
    root: &mut Vec<(String, Toml)>,
    path: &[String],
    value: Toml,
    line: usize,
) -> Result<(), TomlError> {
    let (last, parents) = path.split_last().expect("chemin non vide");
    let parent = table_mut(root, parents, line)?;
    let idx = parent
        .iter()
        .position(|(k, _)| k == last)
        .ok_or_else(|| TomlError {
            message: format!("tableau '{last}' manquant"),
            line,
        })?;
    match &mut parent[idx].1 {
        Toml::Array(items) => {
            items.push(value);
            Ok(())
        }
        _ => Err(TomlError {
            message: format!("'{last}' n'est pas un tableau"),
            line,
        }),
    }
}

fn set_value(
    root: &mut Vec<(String, Toml)>,
    path: &[String],
    value: Toml,
    line: usize,
) -> Result<(), TomlError> {
    let (last, parents) = path.split_last().expect("chemin non vide");
    // si on est dans un [[array]], insère dans la dernière table du tableau
    let parent = if parents.is_empty() {
        root
    } else {
        // dernier segment des parents peut être un Array (tableau de tables)
        resolve_parent(root, parents, line)?
    };
    match parent.iter().position(|(k, _)| k == last) {
        Some(i) => {
            parent[i].1 = value;
            Ok(())
        }
        None => {
            parent.push((last.clone(), value));
            Ok(())
        }
    }
}

fn resolve_parent<'a>(
    root: &'a mut Vec<(String, Toml)>,
    parents: &[String],
    line: usize,
) -> Result<&'a mut Vec<(String, Toml)>, TomlError> {
    let mut current = root;
    for part in parents {
        let idx = current
            .iter()
            .position(|(k, _)| k == part)
            .ok_or_else(|| TomlError {
                message: format!("section '{part}' manquante"),
                line,
            })?;
        match &mut current[idx].1 {
            Toml::Table(t) => current = t,
            Toml::Array(items) => {
                let last = items.last_mut().ok_or_else(|| TomlError {
                    message: format!("tableau '{part}' vide"),
                    line,
                })?;
                match last {
                    Toml::Table(t) => current = t,
                    _ => {
                        return Err(TomlError {
                            message: format!("'{part}' n'est pas un tableau de tables"),
                            line,
                        })
                    }
                }
            }
            _ => {
                return Err(TomlError {
                    message: format!("'{part}' n'est pas une table"),
                    line,
                })
            }
        }
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# commentaire
[server]
listen_ip = "192.168.1.10"   # commentaire en ligne
port = 8080
token = "jeton # pas un commentaire"

[collector]
interval_secs = 2

[[input.shortcuts]]
id = "media.play_pause"
profile = "media"
action = "media_play_pause"

[[input.shortcuts]]
id = "system.lock_session"
profile = "system"
action = "lock_session"

[integrations.weather]
enabled = true
latitude = 48.85
gt = 90.0
"#;

    #[test]
    fn parse_sample() {
        let root = parse(SAMPLE).expect("parse OK");
        assert_eq!(
            root.get("server.listen_ip").and_then(Toml::as_str),
            Some("192.168.1.10")
        );
        assert_eq!(root.get("server.port").and_then(Toml::as_int), Some(8080));
        assert_eq!(
            root.get("server.token").and_then(Toml::as_str),
            Some("jeton # pas un commentaire")
        );
        assert_eq!(
            root.get("collector.interval_secs").and_then(Toml::as_int),
            Some(2)
        );
        let shortcuts = root
            .get("input.shortcuts")
            .and_then(Toml::as_array)
            .expect("array");
        assert_eq!(shortcuts.len(), 2);
        assert_eq!(
            shortcuts[0].get("id").and_then(Toml::as_str),
            Some("media.play_pause")
        );
        assert_eq!(
            shortcuts[1].get("action").and_then(Toml::as_str),
            Some("lock_session")
        );
        assert_eq!(
            root.get("integrations.weather.enabled")
                .and_then(Toml::as_bool),
            Some(true)
        );
        assert_eq!(
            root.get("integrations.weather.latitude")
                .and_then(Toml::as_float),
            Some(48.85)
        );
        assert_eq!(
            root.get("integrations.weather.gt").and_then(Toml::as_float),
            Some(90.0)
        );
    }

    #[test]
    fn parse_erreurs() {
        assert!(parse("[section\nkey = 1").is_err());
        assert!(parse("key = \"unterminated").is_err());
        assert!(
            parse("key = [1,2]").is_err(),
            "les tableaux inline ne sont pas supportés"
        );
        assert!(parse("= 1").is_err());
    }

    #[test]
    fn get_chemin_inconnu() {
        let root = parse("[a]\nb = 1\n").unwrap();
        assert!(root.get("a.c").is_none());
        assert!(root.get("x.y").is_none());
    }
}
