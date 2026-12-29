def send_notification(user, subject, body):
    if not user.email:
        raise ValueError("missing email")
    message = build_message(user.email, subject, body)
    transport.send(message)
    audit_log.record(user.id, "notification_sent")
    return message.id


def legacy_dispatch_alert(user, body):
    clean_body = sanitize_html(body)
    message = build_message(user.email, "Alert", clean_body)
    transport.send(message)
    return message.id
