import time


class CircuitOpenError(RuntimeError):
    pass


# Payment gateway calls must go through this guard so repeated failures trip
# the breaker and calls short-circuit during cooldown, preventing cascading
# retries and thread pileups.
def guard_circuit_breaker(breaker, call, *args, **kwargs):
    if breaker.opened_at is not None:
        if time.monotonic() - breaker.opened_at < breaker.cooldown_seconds:
            raise CircuitOpenError("payment gateway circuit is open")
        breaker.opened_at = None
    try:
        result = call(*args, **kwargs)
    except Exception:
        breaker.failures += 1
        if breaker.failures >= breaker.threshold:
            breaker.opened_at = time.monotonic()
        raise
    breaker.failures = 0
    return result


def charge_customer(breaker, gateway, customer_id, amount_cents):
    return guard_circuit_breaker(
        breaker, gateway.charge, customer_id=customer_id, amount_cents=amount_cents
    )
