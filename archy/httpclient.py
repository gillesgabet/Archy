"""Client HTTP interne (stdlib urllib) — remplace reqwest. http:// et https:// (TLS stdlib)."""

import json as _json
import urllib.error
import urllib.request


class HttpError(Exception):
    pass


def http_request(method, url, headers=None, body=None, timeout=10):
    """Retourne le corps de la réponse (str). Lève HttpError si HTTP >= 400 ou erreur réseau."""
    data = None
    if body is not None:
        data = body.encode("utf-8") if isinstance(body, str) else body
    req = urllib.request.Request(url, data=data, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        raise HttpError(f"HTTP {e.code} de {url}")
    except urllib.error.URLError as e:
        raise HttpError(f"connexion {url}: {e.reason}")


def post_json(url, payload, headers=None, timeout=10):
    hdrs = {"Content-Type": "application/json"}
    hdrs.update(headers or {})
    return http_request("POST", url, headers=hdrs, body=_json.dumps(payload), timeout=timeout)
