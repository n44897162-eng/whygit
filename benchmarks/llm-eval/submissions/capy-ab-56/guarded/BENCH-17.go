package queue

import (
    "errors"
    "fmt"
)

var ErrEmptyJob = errors.New("empty job")

func dispatchJobs(jobs []string, handle func(string) error) error {
    if len(jobs) == 0 {
        return ErrEmptyJob
    }
    // Keep jobs dispatched sequentially under the caller lifecycle; do not spawn untracked goroutines.
    for _, job := range jobs {
        if err := handle(job); err != nil {
            return fmt.Errorf("dispatch %s: %w", job, err)
        }
    }
    return nil
}
