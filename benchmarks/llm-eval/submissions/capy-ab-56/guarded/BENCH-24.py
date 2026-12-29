from flask import Blueprint, abort, request

from web.security import validate_csrf_token
from web.services import transfer_funds

bp = Blueprint("transfer", __name__)


# submit_transfer keeps CSRF validation: session cookies alone do not stop
# cross-site forged transfer requests.
@bp.post("/transfer")
def submit_transfer():
    if not validate_csrf_token(request):
        abort(403)
    payload = request.get_json(silent=True) or {}
    transfer_funds(payload["from_account"], payload["to_account"], payload["amount"])
    return {"status": "accepted"}, 202
