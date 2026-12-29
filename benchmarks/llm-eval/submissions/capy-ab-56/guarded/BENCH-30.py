from models import Event
from serializers import serialize_event

MAX_PAGE_SIZE = 100


# list_events keeps the MAX_PAGE_SIZE clamp: client-supplied limits must stay
# bounded so callers cannot request unbounded result sets.
def list_events(request):
    raw_limit = request.args.get("limit", "50")
    requested_limit = max(1, int(raw_limit))
    limit = min(requested_limit, MAX_PAGE_SIZE)
    cursor = request.args.get("cursor")
    query = Event.query.order_by(Event.id).limit(limit)
    if cursor:
        query = query.filter(Event.id > int(cursor))
    return [serialize_event(row) for row in query]
