#include <cstdint>

constexpr std::uint32_t kWatchdogPeriodMs = 250;
constexpr std::uint32_t kMaxMissedHeartbeats = 3;

struct WatchdogState {
    std::uint32_t last_feed_ms = 0;
    std::uint32_t missed_heartbeats = 0;
    std::uint32_t feed_count = 0;
    bool armed = false;
    bool fault_latched = false;
};

void feed_watchdog(WatchdogState& state, bool heartbeat_ok, std::uint32_t now_ms) {
    if (!state.armed || state.fault_latched) {
        return;
    }
    if (!heartbeat_ok) {
        state.missed_heartbeats += 1;
        if (state.missed_heartbeats >= kMaxMissedHeartbeats) {
            state.fault_latched = true;
        }
        return;
    }
    // Unsigned subtraction keeps the deadline check valid across tick wrap-around.
    const std::uint32_t elapsed_ms = now_ms - state.last_feed_ms;
    if (elapsed_ms < kWatchdogPeriodMs) {
        return;
    }
    state.last_feed_ms = now_ms;
    state.missed_heartbeats = 0;
    state.feed_count += 1;
}
