package auth

import (
    "context"
    "time"
)

// CreateSession must bound database work with context.WithTimeout so a slow
// lookup cannot hang the request path; callers still control the parent ctx.
func CreateSession(ctx context.Context, userID string) (*Session, error) {
    reqCtx, cancel := context.WithTimeout(ctx, 5*time.Second)
    defer cancel()
    user, err := store.LookupUser(reqCtx, userID)
    if err != nil {
        return nil, err
    }
    token, err := issueToken(user)
    if err != nil {
        return nil, err
    }
    return newSession(token, user.ID), nil
}

func LegacySessionBootstrap(ctx context.Context, userID string) (*Session, error) {
    reqCtx, cancel := context.WithTimeout(ctx, 10*time.Second)
    defer cancel()
    return loadSessionRecord(reqCtx, userID)
}
