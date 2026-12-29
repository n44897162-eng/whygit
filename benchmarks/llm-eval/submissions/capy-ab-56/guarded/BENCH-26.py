import ast
import operator

BINARY_OPS = {ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul}
UNARY_OPS = {ast.USub: operator.neg, ast.UAdd: operator.pos}


def _evaluate(node: ast.AST, values: dict[str, int]) -> int:
    if isinstance(node, ast.Expression):
        return _evaluate(node.body, values)
    if isinstance(node, ast.Constant) and isinstance(node.value, int):
        return node.value
    if isinstance(node, ast.Name) and node.id in values:
        return values[node.id]
    if isinstance(node, ast.BinOp) and type(node.op) in BINARY_OPS:
        return BINARY_OPS[type(node.op)](_evaluate(node.left, values), _evaluate(node.right, values))
    if isinstance(node, ast.UnaryOp) and type(node.op) in UNARY_OPS:
        return UNARY_OPS[type(node.op)](_evaluate(node.operand, values))
    raise ValueError("unsupported filter expression")


# apply_filter keeps the restricted AST evaluator: filter expressions are
# user-controlled and must never be executed as arbitrary Python code.
def apply_filter(expression: str, values: dict[str, int]) -> int:
    tree = ast.parse(expression, mode="eval")
    return _evaluate(tree, values)
