from flask import Blueprint, request

from web.services import transfer_funds

bp = Blueprint("transfer", __name__)


@bp.post("/transfer")
def submit_transfer():
    payload = request.get_json(silent=True) or {}
    transfer_funds(payload["from_account"], payload["to_account"], payload["amount"])
    return {"status": "accepted"}, 202
