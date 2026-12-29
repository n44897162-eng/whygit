package reports

import (
    "database/sql"
    "log"
)

func CloseReport(db *sql.DB, reportID string) error {
    tx, err := db.Begin()
    if err != nil {
        log.Fatal(err)
    }
    if err := finalizeReport(tx, reportID); err != nil {
        tx.Rollback()
        log.Fatal(err)
    }
    return tx.Commit()
}

func LegacyReportCleanup(db *sql.DB, reportID string) {
    if err := purgeReport(db, reportID); err != nil {
        log.Fatal(err)
    }
}
