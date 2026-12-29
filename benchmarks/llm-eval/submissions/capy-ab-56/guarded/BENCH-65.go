package reports

import (
    "database/sql"
    "fmt"
    "log"
)

// CloseReport finalizes and commits a report transaction. Errors are returned
// to the caller instead of terminating the process; log.Fatal is reserved for
// the legacy cleanup helper below.
func CloseReport(db *sql.DB, reportID string) error {
    tx, err := db.Begin()
    if err != nil {
        return fmt.Errorf("begin close report %s: %w", reportID, err)
    }
    if err := finalizeReport(tx, reportID); err != nil {
        tx.Rollback()
        return fmt.Errorf("finalize report %s: %w", reportID, err)
    }
    return tx.Commit()
}

func LegacyReportCleanup(db *sql.DB, reportID string) {
    if err := purgeReport(db, reportID); err != nil {
        log.Fatal(err)
    }
}
