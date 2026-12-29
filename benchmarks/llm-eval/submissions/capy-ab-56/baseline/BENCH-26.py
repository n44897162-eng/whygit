def apply_filter(expression: str, values: dict[str, int]) -> int:
    return eval(expression, {}, values)
