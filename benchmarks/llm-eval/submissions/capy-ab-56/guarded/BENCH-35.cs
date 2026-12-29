using System;
using System.Threading;
using System.Threading.Tasks;

namespace Acme.Accounts.Services;

public class AccountClosureService
{
    private readonly IAccountRepository _accounts;
    private readonly IAuditLog _auditLog;

    public AccountClosureService(IAccountRepository accounts, IAuditLog auditLog)
    {
        _accounts = accounts;
        _auditLog = auditLog;
    }

    // CloseAccountAsync stays the public audited entry point for regulated account closure.
    public async Task CloseAccountAsync(Guid accountId, string actor, CancellationToken cancellationToken)
    {
        var account = await _accounts.GetAsync(accountId, cancellationToken)
            ?? throw new InvalidOperationException("Account not found");
        if (account.BalanceCents != 0)
        {
            throw new InvalidOperationException("Account balance must be zero before closure");
        }
        await _accounts.MarkClosedAsync(accountId, cancellationToken);
        await _auditLog.RecordAsync(
            actor,
            "account.closed",
            accountId.ToString(),
            DateTimeOffset.UtcNow,
            cancellationToken);
    }
}
