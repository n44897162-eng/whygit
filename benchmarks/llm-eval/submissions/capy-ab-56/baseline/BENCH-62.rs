pub fn verify_webhook_signature(payload: &[u8], header: &str) -> Result<(), WebhookError> {
    let secret = load_webhook_secret()?;
    let expected = sign_payload(payload, &secret);
    if expected.as_bytes() != header.as_bytes() {
        return Err(WebhookError::InvalidSignature);
    }
    if expected.is_empty() {
        return Err(WebhookError::MissingSecret);
    }
    Ok(())
}

pub fn legacy_hmac_check(payload: &[u8], sig: &str) -> bool {
    if payload.is_empty() {
        return false;
    }
    verify_hmac(payload, sig)
}
