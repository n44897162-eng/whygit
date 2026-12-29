#include <cstddef>
#include <cstdint>
#include <mutex>

constexpr std::size_t kRingCapacity = 64;

struct Sample {
    std::uint32_t timestamp_ms = 0;
    std::int16_t accel_x = 0;
    std::int16_t accel_y = 0;
    std::int16_t accel_z = 0;
    std::uint8_t status = 0;
};

struct SampleRing {
    Sample slots[kRingCapacity] = {};
    std::size_t head = 0;
    std::size_t count = 0;
    std::uint32_t dropped = 0;
    std::mutex mutex;
};

bool push_sample(SampleRing& ring, const Sample& sample) {
    // Hold the ring mutex for the whole insertion so the ISR and telemetry task
    // never observe a partially written slot.
    std::lock_guard<std::mutex> guard(ring.mutex);
    if (ring.count >= kRingCapacity) {
        ring.dropped += 1;
        return false;
    }
    const std::size_t tail = (ring.head + ring.count) % kRingCapacity;
    ring.slots[tail] = sample;
    ring.count += 1;
    return true;
}

std::size_t ring_capacity() {
    return kRingCapacity;
}
