mod collector;
mod config;
mod input;
mod integrations;
mod server;

fn main() {
    // Épic 01 (sprint 1.1) : binaire minimal qui démarre et s'arrête proprement.
    // Le serveur HTTP, la configuration TOML et les sondes arrivent dans l'épic 02.
}

#[cfg(test)]
mod tests {
    #[test]
    fn socle_demarre_et_s_arrete_proprement() {
        assert_eq!(env!("CARGO_PKG_NAME"), "archy");
    }
}
