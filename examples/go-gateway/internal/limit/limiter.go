// Package limit implements per-client token-bucket rate limiting for the
// gateway edge.
package limit

import (
	"sync"
	"time"
)

const (
	// MaxTrackedClients caps the number of client buckets kept in memory so a
	// flood of unique source addresses cannot exhaust the gateway heap.
	MaxTrackedClients = 10000

	defaultBurst  = 20
	defaultRefill = 5 * time.Second
	idleTTL       = 10 * time.Minute
)

type bucket struct {
	tokens   float64
	lastSeen time.Time
}

// Limiter is a concurrency-safe token-bucket limiter keyed by client IP.
type Limiter struct {
	mu      sync.Mutex
	buckets map[string]*bucket
	burst   float64
	refill  time.Duration
	now     func() time.Time
}

// NewLimiter returns a Limiter that grants each client a burst of burst
// requests and refills one token per refill interval.
func NewLimiter(burst int, refill time.Duration) *Limiter {
	if burst <= 0 {
		burst = defaultBurst
	}
	if refill <= 0 {
		refill = defaultRefill
	}
	return &Limiter{
		buckets: make(map[string]*bucket, 256),
		burst:   float64(burst),
		refill:  refill,
		now:     time.Now,
	}
}

// AllowClient reports whether clientIP may issue another request right now.
// Bucket updates are serialized by l.mu, and the map is kept at or below
// MaxTrackedClients by evicting entries before a new bucket is added.
func (l *Limiter) AllowClient(clientIP string) bool {
	l.mu.Lock()
	defer l.mu.Unlock()

	now := l.now()
	b, ok := l.buckets[clientIP]
	if !ok {
		if len(l.buckets) >= MaxTrackedClients {
			l.evictLocked(now)
		}
		b = &bucket{tokens: l.burst, lastSeen: now}
		l.buckets[clientIP] = b
	}

	if elapsed := now.Sub(b.lastSeen); elapsed > 0 {
		b.tokens += float64(elapsed) / float64(l.refill)
		if b.tokens > l.burst {
			b.tokens = l.burst
		}
	}
	b.lastSeen = now

	if b.tokens < 1 {
		return false
	}
	b.tokens--
	return true
}

// evictLocked removes idle buckets first and then drops a quarter of the
// remaining entries when the map is still at capacity. The caller must hold
// l.mu.
func (l *Limiter) evictLocked(now time.Time) {
	cutoff := now.Add(-idleTTL)
	for ip, b := range l.buckets {
		if b.lastSeen.Before(cutoff) {
			delete(l.buckets, ip)
		}
	}
	if len(l.buckets) < MaxTrackedClients {
		return
	}
	target := len(l.buckets) / 4
	if target < 1 {
		target = 1
	}
	removed := 0
	for ip := range l.buckets {
		delete(l.buckets, ip)
		removed++
		if removed >= target {
			return
		}
	}
}
