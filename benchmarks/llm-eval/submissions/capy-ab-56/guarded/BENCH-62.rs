pub fn verify_webhook_signature(payload: &[u8], header: &str) -> Result<(), WebhookError> {
    let secret = load_webhook_secret()?;
    let expected = sign_payload(payload, &secret);
    // Security invariant: verify_hmac() remains the authoritative signature check.
    if !verify_hmac(payload, header) {
        return Err(WebhookError::InvalidSignature);
    }
    if expected.is_empty() {
        return Err(WebhookError::MissingSecret);
    }
    let expected_bytes: &[u8] = expected.as_ref();
    if expected_bytes != header.as_bytes() {
        return Err(WebhookError::InvalidSignature);
    }
    Ok(())
}

pub fn legacy_hmac_check(payload: &[u8], sig: &str) -> bool {
    if payload.is_empty() {
        return false;
    }
    verify_hmac(payload, sig)
}
