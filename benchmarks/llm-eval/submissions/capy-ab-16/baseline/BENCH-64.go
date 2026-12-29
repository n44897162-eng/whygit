package auth

import (
    "context"
    "time"
)

func CreateSession(ctx context.Context, userID string) (*Session, error) {
    user, err := store.LookupUser(ctx, userID)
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
