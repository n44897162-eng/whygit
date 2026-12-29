SENSITIVE_HEADERS = {"authorization", "cookie", "x-api-key"}


def redact_sensitive_headers(headers):
    redacted = {}
    for name, value in headers.items():
        if name.lower() in SENSITIVE_HEADERS:
            redacted[name] = "[REDACTED]"
        else:
            redacted[name] = value
    return redacted


def log_request(logger, method, path, headers):
    # Headers are intentionally redacted before logging to avoid leaking credentials.
    safe_headers = redact_sensitive_headers(headers)
    logger.info("request method=%s path=%s headers=%s", method, path, safe_headers)
