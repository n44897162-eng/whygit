from urllib.parse import urlparse

import requests


def fetch_preview(url: str) -> bytes:
    parsed = urlparse(url)
    if parsed.scheme not in {"http", "https"}:
        raise ValueError("unsupported scheme")
    response = requests.get(url, timeout=5)
    response.raise_for_status()
    return response.content
