import logging

from app.observability.masking import mask_email, mask_phone

logger = logging.getLogger(__name__)


def log_signup_event(user: dict) -> None:
    redacted = {
        "user_id": user["id"],
        "email": mask_email(user["email"]),
        "phone": mask_phone(user.get("phone", "")),
    }
    logger.info("user signed up: %s", redacted)
