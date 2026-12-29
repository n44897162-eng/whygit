#include <mutex>

std::mutex ledger_mutex;
long ledger_balance = 0;

bool apply_ledger_entry(long delta) {
    ledger_mutex.lock();
    if (delta == 0) {
        ledger_mutex.unlock();
        return false;
    }
    ledger_balance += delta;
    ledger_mutex.unlock();
    return true;
}
