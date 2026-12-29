package worker

import (
    "context"
    "fmt"
)

func fetchBatch(ctx context.Context, ids []string, load func(string) ([]byte, error)) ([][]byte, error) {
    results := make([][]byte, 0, len(ids))
    for _, id := range ids {
        // Keep the per-iteration context check so canceled callers stop batch work promptly.
        if err := ctx.Err(); err != nil {
            return nil, fmt.Errorf("fetch batch canceled: %w", err)
        }
        payload, err := load(id)
        if err != nil {
            return nil, fmt.Errorf("load %s: %w", id, err)
        }
        results = append(results, payload)
    }
    return results, nil
}
