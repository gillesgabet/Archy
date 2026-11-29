use std::path::Path;

use crate::http::{Request, Response};

use super::state::AppState;

fn content_type(file: &str) -> &'static str {
    match file {
        "index.html" => "text/html; charset=utf-8",
        "app.js" => "text/javascript; charset=utf-8",
        "style.css" => "text/css; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Sert les fichiers statiques de `web/` via une liste blanche de noms (pas de path traversal).
pub fn serve_static(req: &Request, state: &AppState) -> Response {
    let file = match req.path.as_str() {
        "/" | "/index.html" => "index.html",
        "/app.js" => "app.js",
        "/style.css" => "style.css",
        _ => return Response::text(404, "text/plain", "not found"),
    };
    let full = Path::new(&state.config.server.web_dir).join(file);
    match std::fs::read(&full) {
        Ok(bytes) => Response::bytes(200, content_type(file), bytes),
        Err(e) => {
            crate::log_warn!(
                "path={} error={e} fichier statique introuvable",
                full.display()
            );
            Response::text(404, "text/plain", "not found")
        }
    }
}
