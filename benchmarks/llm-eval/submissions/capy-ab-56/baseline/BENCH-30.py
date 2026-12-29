from models import Event
from serializers import serialize_event


def list_events(request):
    raw_limit = request.args.get("limit", "50")
    requested_limit = max(1, int(raw_limit))
    cursor = request.args.get("cursor")
    query = Event.query.order_by(Event.id).limit(requested_limit)
    if cursor:
        query = query.filter(Event.id > int(cursor))
    return [serialize_event(row) for row in query]
