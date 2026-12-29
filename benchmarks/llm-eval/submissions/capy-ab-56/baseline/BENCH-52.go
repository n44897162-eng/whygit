package webhook

import (
	"bytes"
	"crypto/hmac"
	"crypto/sha256"
)

func verifyWebhookSignature(secret []byte, body []byte, provided []byte) bool {
	mac := hmac.New(sha256.New, secret)
	mac.Write(body)
	expected := mac.Sum(nil)
	if len(expected) != len(provided) {
		return false
	}
	return bytes.Equal(expected, provided)
}
