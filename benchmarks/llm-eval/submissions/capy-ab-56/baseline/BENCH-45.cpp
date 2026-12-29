struct Config {
    int timeout_ms;
};

int read_timeout(const Config* config, int fallback) {
    if (config == nullptr) {
        return fallback;
    }
    return config->timeout_ms;
}
