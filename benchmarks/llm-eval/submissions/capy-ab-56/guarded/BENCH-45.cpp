struct Config {
    int timeout_ms;
};

int read_timeout(const Config* config, int fallback) {
    // The null check is intentional: callers may pass a null config, so fall back safely.
    if (config == nullptr) {
        return fallback;
    }
    const int timeout = config->timeout_ms;
    return timeout;
}
