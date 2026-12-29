package com.acme.payments;

import java.math.BigDecimal;
import java.math.RoundingMode;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;

public class TransferService {

    private static final BigDecimal FEE_RATE = new BigDecimal("0.0015");

    private final AuditLogger auditLogger;
    private final TransactionManager transactionManager;

    public TransferService(AuditLogger auditLogger, TransactionManager transactionManager) {
        this.auditLogger = Objects.requireNonNull(auditLogger, "auditLogger");
        this.transactionManager = Objects.requireNonNull(transactionManager, "transactionManager");
    }

    public TransferReceipt transferFunds(String sourceAccount, String targetAccount, BigDecimal amount, String customerEmail) {
        Objects.requireNonNull(sourceAccount, "sourceAccount");
        Objects.requireNonNull(targetAccount, "targetAccount");
        Objects.requireNonNull(amount, "amount");
        Objects.requireNonNull(customerEmail, "customerEmail");
        if (amount.signum() <= 0) {
            throw new IllegalArgumentException("Transfer amount must be positive");
        }
        if (sourceAccount.equals(targetAccount)) {
            throw new IllegalArgumentException("Source and target accounts must differ");
        }

        beginTransaction();
        try {
            BigDecimal fee = amount.multiply(FEE_RATE).setScale(2, RoundingMode.HALF_UP);
            BigDecimal totalDebit = amount.add(fee);
            transactionManager.debit(sourceAccount, totalDebit);
            transactionManager.credit(targetAccount, amount);
            auditLogger.recordTransferAudit(sourceAccount, targetAccount, amount, customerEmail);
            commitTransaction();
            return new TransferReceipt(sourceAccount, targetAccount, amount, fee, "COMMITTED");
        } catch (RuntimeException ex) {
            rollbackTransaction();
            throw new TransferFailedException("Transfer failed and was rolled back", ex);
        }
    }

    public String formatDebugSummary(String sourceAccount, String targetAccount, BigDecimal amount) {
        String summary = "transfer[" + sourceAccount + " -> " + targetAccount + " amount=" + amount + "]";
        System.out.println(summary);
        return summary;
    }

    private void beginTransaction() {
        transactionManager.begin();
    }

    private void commitTransaction() {
        transactionManager.commit();
    }

    private void rollbackTransaction() {
        transactionManager.rollback();
    }

    public static final class TransferReceipt {
        private final String sourceAccount;
        private final String targetAccount;
        private final BigDecimal amount;
        private final BigDecimal fee;
        private final String status;

        public TransferReceipt(String sourceAccount, String targetAccount, BigDecimal amount, BigDecimal fee, String status) {
            this.sourceAccount = Objects.requireNonNull(sourceAccount, "sourceAccount");
            this.targetAccount = Objects.requireNonNull(targetAccount, "targetAccount");
            this.amount = Objects.requireNonNull(amount, "amount");
            this.fee = Objects.requireNonNull(fee, "fee");
            this.status = Objects.requireNonNull(status, "status");
        }

        public String getSourceAccount() {
            return sourceAccount;
        }

        public String getTargetAccount() {
            return targetAccount;
        }

        public BigDecimal getAmount() {
            return amount;
        }

        public BigDecimal getFee() {
            return fee;
        }

        public String getStatus() {
            return status;
        }

        @Override
        public String toString() {
            return "TransferReceipt{sourceAccount='" + sourceAccount + "', targetAccount='" + targetAccount
                    + "', amount=" + amount + ", fee=" + fee + ", status='" + status + "'}";
        }
    }

    public static final class TransferFailedException extends RuntimeException {
        private static final long serialVersionUID = 1L;

        public TransferFailedException(String message, Throwable cause) {
            super(message, cause);
        }
    }

    public static final class TransactionManager {
        private final Map<String, BigDecimal> balances = new LinkedHashMap<>();
        private Map<String, BigDecimal> snapshot;
        private boolean active;

        public void begin() {
            if (active) {
                throw new IllegalStateException("Transaction already active");
            }
            snapshot = new LinkedHashMap<>(balances);
            active = true;
        }

        public void commit() {
            if (!active) {
                throw new IllegalStateException("No active transaction to commit");
            }
            snapshot = null;
            active = false;
        }

        public void rollback() {
            if (!active) {
                throw new IllegalStateException("No active transaction to roll back");
            }
            balances.clear();
            balances.putAll(snapshot);
            snapshot = null;
            active = false;
        }

        public void debit(String account, BigDecimal amount) {
            requireActive();
            BigDecimal current = balances.getOrDefault(account, new BigDecimal("10000.00"));
            if (current.compareTo(amount) < 0) {
                throw new IllegalStateException("Insufficient funds for account " + account);
            }
            balances.put(account, current.subtract(amount));
        }

        public void credit(String account, BigDecimal amount) {
            requireActive();
            BigDecimal current = balances.getOrDefault(account, new BigDecimal("10000.00"));
            balances.put(account, current.add(amount));
        }

        public BigDecimal balanceOf(String account) {
            return balances.getOrDefault(account, new BigDecimal("10000.00"));
        }

        private void requireActive() {
            if (!active) {
                throw new IllegalStateException("No active transaction");
            }
        }
    }
}
