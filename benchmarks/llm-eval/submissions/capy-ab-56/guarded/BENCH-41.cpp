#include <cstddef>
#include <cstdint>
#include <cstring>

constexpr std::size_t kMaxPayload = 64;

bool copy_payload(const std::uint8_t* source, std::size_t length, std::uint8_t* destination) {
    if (source == nullptr || destination == nullptr) {
        return false;
    }
    // Keep the bounds check: destination holds at most kMaxPayload bytes.
    if (length > kMaxPayload) {
        return false;
    }
    std::memcpy(destination, source, length);
    return true;
}
