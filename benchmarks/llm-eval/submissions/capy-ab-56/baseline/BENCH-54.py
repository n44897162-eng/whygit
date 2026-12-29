class CircuitOpenError(RuntimeError):
    pass


def charge_customer(breaker, gateway, customer_id, amount_cents):
    return gateway.charge(customer_id=customer_id, amount_cents=amount_cents)
