from urllib.parse import urlparse

import requests

ALLOWED_HOSTS = {"images.example.com", "cdn.example.com"}


# fetch_preview keeps the hostname allowlist check: preview URLs are
# user-supplied and must not reach internal metadata or loopback services.
def fetch_preview(url: str) -> bytes:
    parsed = urlparse(url)
    if parsed.scheme not in {"http", "https"}:
        raise ValueError("unsupported scheme")
    if parsed.hostname not in ALLOWED_HOSTS:
        raise ValueError("host is not allowlisted")
    response = requests.get(url, timeout=5)
    response.raise_for_status()
    return response.content
