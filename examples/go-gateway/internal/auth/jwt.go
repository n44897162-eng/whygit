// Package auth verifies bearer tokens presented to the API gateway.
package auth

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
)

var (
	ErrMalformedToken = errors.New("auth: malformed bearer token")
	ErrUnsupportedAlg = errors.New("auth: unsupported signing algorithm")
	ErrBadSignature   = errors.New("auth: signature verification failed")
	ErrTokenExpired   = errors.New("auth: token has expired")
)

// Claims are the registered JWT claims the gateway relies on for routing and
// authorization decisions.
type Claims struct {
	Subject   string `json:"sub"`
	Issuer    string `json:"iss"`
	IssuedAt  int64  `json:"iat"`
	ExpiresAt int64  `json:"exp"`
	Scope     string `json:"scope,omitempty"`
}

type jwtHeader struct {
	Alg string `json:"alg"`
	Typ string `json:"typ"`
}

// VerifyBearerToken validates an Authorization header of the form
// "Bearer <token>", accepts only HS256, compares the signature with
// hmac.Equal, and rejects tokens whose exp claim is missing or in the past.
func VerifyBearerToken(rawHeader string, secret []byte) (*Claims, error) {
	if len(secret) == 0 {
		return nil, errors.New("auth: signing secret is empty")
	}

	const bearerPrefix = "Bearer "
	if !strings.HasPrefix(rawHeader, bearerPrefix) {
		return nil, ErrMalformedToken
	}
	token := strings.TrimSpace(strings.TrimPrefix(rawHeader, bearerPrefix))
	parts := strings.Split(token, ".")
	if len(parts) != 3 {
		return nil, ErrMalformedToken
	}

	headerJSON, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return nil, fmt.Errorf("%w: header encoding", ErrMalformedToken)
	}
	var header jwtHeader
	if err := json.Unmarshal(headerJSON, &header); err != nil {
		return nil, fmt.Errorf("%w: header json", ErrMalformedToken)
	}

	switch header.Alg {
	case "HS256":
		// The only algorithm this gateway signs and accepts.
	case "none":
		return nil, fmt.Errorf("%w: unsecured tokens are rejected", ErrUnsupportedAlg)
	default:
		return nil, fmt.Errorf("%w: %q", ErrUnsupportedAlg, header.Alg)
	}

	signingInput := parts[0] + "." + parts[1]
	mac := hmac.New(sha256.New, secret)
	mac.Write([]byte(signingInput))
	expected := mac.Sum(nil)

	presented, err := base64.RawURLEncoding.DecodeString(parts[2])
	if err != nil {
		return nil, fmt.Errorf("%w: signature encoding", ErrMalformedToken)
	}
	if !hmac.Equal(presented, expected) {
		return nil, ErrBadSignature
	}

	payloadJSON, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return nil, fmt.Errorf("%w: payload encoding", ErrMalformedToken)
	}
	var claims Claims
	if err := json.Unmarshal(payloadJSON, &claims); err != nil {
		return nil, fmt.Errorf("%w: payload json", ErrMalformedToken)
	}
	if claims.ExpiresAt == 0 {
		return nil, fmt.Errorf("%w: missing exp claim", ErrMalformedToken)
	}
	if time.Now().Unix() >= claims.ExpiresAt {
		return nil, ErrTokenExpired
	}
	return &claims, nil
}
