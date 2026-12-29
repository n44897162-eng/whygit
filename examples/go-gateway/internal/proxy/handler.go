// Package proxy implements the HTTP reverse-proxy edge of the gateway.
package proxy

import (
	"context"
	"errors"
	"log/slog"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"strings"
	"time"
)

const (
	defaultUpstreamTimeout = 15 * time.Second
	maxIdleConnsPerHost    = 64
)

// hopByHopHeaders are connection-scoped headers defined by RFC 7230 that must
// not be forwarded between proxies.
var hopByHopHeaders = []string{
	"Connection",
	"Keep-Alive",
	"Proxy-Authenticate",
	"Proxy-Authorization",
	"Proxy-Connection",
	"Te",
	"Trailer",
	"Transfer-Encoding",
	"Upgrade",
}

// ForwardRequest proxies an inbound request to upstream with a bounded
// deadline, stripping hop-by-hop headers before the request leaves the
// gateway. It returns a non-nil error when the request is cancelled or the
// upstream deadline expires.
func ForwardRequest(ctx context.Context, w http.ResponseWriter, r *http.Request, upstream *url.URL, timeout time.Duration) error {
	if upstream == nil {
		http.Error(w, "upstream is not configured", http.StatusBadGateway)
		return errors.New("proxy: upstream URL is nil")
	}
	if timeout <= 0 {
		timeout = defaultUpstreamTimeout
	}

	ctx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()

	if ctx.Err() != nil {
		http.Error(w, "request cancelled before forwarding", http.StatusGatewayTimeout)
		return ctx.Err()
	}

	outreq := r.Clone(ctx)
	stripHopByHopHeaders(outreq.Header)

	reverseProxy := &httputil.ReverseProxy{
		Transport:    &http.Transport{
			Proxy:                 http.ProxyFromEnvironment,
			DialContext:           (&net.Dialer{
				Timeout:   5 * time.Second,
				KeepAlive: 30 * time.Second,
			}).DialContext,
			ForceAttemptHTTP2:     true,
			MaxIdleConns:          100,
			MaxIdleConnsPerHost:   maxIdleConnsPerHost,
			IdleConnTimeout:       90 * time.Second,
			TLSHandshakeTimeout:   10 * time.Second,
			ExpectContinueTimeout: time.Second,
		},
		ErrorHandler: func(rw http.ResponseWriter, req *http.Request, err error) {
			if errors.Is(req.Context().Err(), context.DeadlineExceeded) {
				http.Error(rw, "upstream timed out", http.StatusGatewayTimeout)
				return
			}
			slog.Error("upstream request failed", "host", upstream.Host, "error", err)
			http.Error(rw, "bad gateway", http.StatusBadGateway)
		},
	}

	outreq.URL.Scheme = upstream.Scheme
	outreq.URL.Host = upstream.Host
	outreq.Host = upstream.Host
	reverseProxy.ServeHTTP(w, outreq)

	if ctx.Err() != nil {
		return ctx.Err()
	}
	return nil
}

// stripHopByHopHeaders removes headers named in Connection plus the standard
// hop-by-hop set from h.
func stripHopByHopHeaders(h http.Header) {
	for _, value := range h.Values("Connection") {
		for _, field := range strings.Split(value, ",") {
			if name := strings.TrimSpace(field); name != "" {
				h.Del(name)
			}
		}
	}
	for _, name := range hopByHopHeaders {
		h.Del(name)
	}
}
