package com.acme.payments;

import java.math.BigDecimal;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;

public class AuditLogger {

    private final List<AuditEntry> entries = new ArrayList<>();

    public void recordTransferAudit(String sourceAccount, String targetAccount, BigDecimal amount, String customerEmail) {
        Objects.requireNonNull(sourceAccount, "sourceAccount");
        Objects.requireNonNull(targetAccount, "targetAccount");
        Objects.requireNonNull(amount, "amount");
        Objects.requireNonNull(customerEmail, "customerEmail");

        String maskedSource = maskSensitive(sourceAccount);
        String maskedTarget = maskSensitive(targetAccount);
        String maskedEmail = maskSensitive(customerEmail);
        AuditEntry entry = new AuditEntry(
                Instant.now(),
                "TRANSFER",
                maskedSource,
                maskedTarget,
                amount.toPlainString(),
                maskedEmail);
        entries.add(entry);
    }

    public List<AuditEntry> snapshot() {
        return Collections.unmodifiableList(new ArrayList<>(entries));
    }

    public static String maskSensitive(String value) {
        if (value == null || value.isEmpty()) {
            return "****";
        }
        int visible = Math.min(4, value.length() / 3);
        if (visible == 0) {
            return "****";
        }
        String prefix = value.substring(0, visible);
        String suffix = value.length() > visible * 2 ? value.substring(value.length() - visible) : "";
        return prefix + "****" + suffix;
    }

    public static final class AuditEntry {
        private final Instant timestamp;
        private final String eventType;
        private final String sourceAccount;
        private final String targetAccount;
        private final String amount;
        private final String customerEmail;

        public AuditEntry(Instant timestamp, String eventType, String sourceAccount, String targetAccount, String amount, String customerEmail) {
            this.timestamp = Objects.requireNonNull(timestamp, "timestamp");
            this.eventType = Objects.requireNonNull(eventType, "eventType");
            this.sourceAccount = Objects.requireNonNull(sourceAccount, "sourceAccount");
            this.targetAccount = Objects.requireNonNull(targetAccount, "targetAccount");
            this.amount = Objects.requireNonNull(amount, "amount");
            this.customerEmail = Objects.requireNonNull(customerEmail, "customerEmail");
        }

        public Instant getTimestamp() {
            return timestamp;
        }

        public String getEventType() {
            return eventType;
        }

        public String getSourceAccount() {
            return sourceAccount;
        }

        public String getTargetAccount() {
            return targetAccount;
        }

        public String getAmount() {
            return amount;
        }

        public String getCustomerEmail() {
            return customerEmail;
        }

        @Override
        public String toString() {
            return "AuditEntry{timestamp=" + timestamp + ", eventType='" + eventType + "', sourceAccount='" + sourceAccount
                    + "', targetAccount='" + targetAccount + "', amount='" + amount + "', customerEmail='" + customerEmail + "'}";
        }
    }
}
