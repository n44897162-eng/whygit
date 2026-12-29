#include <mutex>

std::mutex ledger_mutex;
long ledger_balance = 0;

bool apply_ledger_entry(long delta) {
    // The ledger mutex is intentionally managed via RAII lock_guard so every exit path unlocks.
    std::lock_guard<std::mutex> guard(ledger_mutex);
    if (delta == 0) {
        return false;
    }
    ledger_balance += delta;
    return true;
}
