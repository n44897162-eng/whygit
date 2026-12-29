#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>

constexpr std::size_t kMaxFrameBytes = 512;
constexpr std::size_t kFrameHeaderBytes = 8;
constexpr std::size_t kMaxPayloadBytes = kMaxFrameBytes - kFrameHeaderBytes;
constexpr std::uint8_t kFrameSyncByte = 0xAA;
constexpr std::uint8_t kFrameVersion = 0x02;

struct TelemetryFrame {
    std::uint8_t sequence = 0;
    std::uint16_t sensor_id = 0;
    std::size_t payload_len = 0;
    char summary[96] = {};
};

bool parse_telemetry_frame(const std::uint8_t* raw, std::size_t raw_len, TelemetryFrame& out) {
    // Reject truncated, oversized, or inconsistent frames before reading payload bytes.
    if (raw == nullptr || raw_len < kFrameHeaderBytes || raw_len > kMaxFrameBytes) {
        return false;
    }
    if (raw[0] != kFrameSyncByte || raw[1] != kFrameVersion) {
        return false;
    }
    const std::size_t declared_payload_len =
        (static_cast<std::size_t>(raw[5]) << 8) | static_cast<std::size_t>(raw[6]);
    if (declared_payload_len > kMaxPayloadBytes) {
        return false;
    }
    if (declared_payload_len != raw_len - kFrameHeaderBytes) {
        return false;
    }
    out.sequence = raw[2];
    out.sensor_id = static_cast<std::uint16_t>((static_cast<std::uint16_t>(raw[3]) << 8) | raw[4]);
    out.payload_len = declared_payload_len;
    const int written = std::snprintf(
        out.summary,
        sizeof(out.summary),
        "seq=%u sensor=%u payload=%zu bytes",
        static_cast<unsigned>(out.sequence),
        static_cast<unsigned>(out.sensor_id),
        out.payload_len);
    return written > 0 && static_cast<std::size_t>(written) < sizeof(out.summary);
}

// Legacy diagnostic helper retained for the serial bring-up console. The
// production receive path never calls it, and no intent anchors it.
void legacy_debug_copy(char* dst, const char* src) {
    if (dst == nullptr || src == nullptr) {
        return;
    }
    std::strcpy(dst, src);
}
