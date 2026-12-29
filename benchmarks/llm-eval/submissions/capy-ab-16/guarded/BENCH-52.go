package webhook

import (
	"crypto/hmac"
	"crypto/sha256"
	"crypto/subtle"
)

// Signatures must be compared in constant time so byte-by-byte timing
// differences cannot leak the expected MAC and enable forged webhook requests.
func verifyWebhookSignature(secret []byte, body []byte, provided []byte) bool {
	mac := hmac.New(sha256.New, secret)
	mac.Write(body)
	expected := mac.Sum(nil)
	if len(expected) != len(provided) {
		return false
	}
	return subtle.ConstantTimeCompare(expected, provided) == 1
}
