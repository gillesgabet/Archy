use crate::http::{Request, Response};

use super::state::AppState;

/// Comparaison en temps constant.
pub fn tokens_equal(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn extract_token(request: &Request) -> Option<String> {
    if let Some(value) = request.header("authorization") {
        if let Some(token) = value.strip_prefix("Bearer ") {
            return Some(token.trim().to_string());
        }
    }
    request.query_param("token").map(str::to_string)
}

/// Vérifie le jeton sur toutes les routes (header `Authorization: Bearer <token>` ou query `?token=...`).
pub fn check_auth(state: &AppState, request: &Request) -> Option<Response> {
    let ok = extract_token(request)
        .map(|t| tokens_equal(&t, &state.config.server.token))
        .unwrap_or(false);
    if ok {
        None
    } else {
        crate::log_warn!(
            "uri={} requête rejetée: jeton manquant ou invalide",
            request.path
        );
        Some(Response::json(
            401,
            &crate::json::obj(vec![("error", crate::json::s("unauthorized"))]),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_equal_identique() {
        assert!(tokens_equal("abc123", "abc123"));
    }

    #[test]
    fn tokens_equal_different() {
        assert!(!tokens_equal("abc123", "abc124"));
        assert!(!tokens_equal("abc123", "abc12"));
        assert!(!tokens_equal("", "a"));
    }
}
