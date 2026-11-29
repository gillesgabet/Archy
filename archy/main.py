"""Point d'entrée : python3 -m archy --config config/default.toml (ou ARCHY_CONFIG)."""

import argparse
import os
import sys

from . import config as config_mod
from . import log
from .server import run
from .state import AppState


def parse_config_path(argv):
    parser = argparse.ArgumentParser(prog="archy", description="Hub local Archy (port Python)")
    parser.add_argument("--config", default=os.environ.get("ARCHY_CONFIG", "config/default.toml"))
    return parser.parse_args(argv).config


def main(argv=None):
    log.init_from_env()
    path = parse_config_path(argv if argv is not None else sys.argv[1:])
    try:
        cfg = config_mod.load(path)
    except config_mod.ConfigError as e:
        log.error(f"path={path} error={e} configuration invalide, démarrage refusé")
        sys.exit(2)
    log.info(f"path={path} listen={cfg['server']['listen_ip']}:{cfg['server']['port']} configuration chargée")
    state = AppState(cfg)
    try:
        run(state, cfg["server"]["listen_ip"], cfg["server"]["port"])
    except OSError as e:
        log.error(f"error={e} arrêt du serveur")
        sys.exit(1)


if __name__ == "__main__":
    main()
