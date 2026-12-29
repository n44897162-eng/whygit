using System;
using System.Data.Common;
using System.Threading;
using System.Threading.Tasks;
using Dapper;

namespace Acme.Ordering.Services;

public class OrderPlacementService
{
    private readonly DbConnection _connection;
    private readonly IInventoryClient _inventoryClient;

    public OrderPlacementService(DbConnection connection, IInventoryClient inventoryClient)
    {
        _connection = connection;
        _inventoryClient = inventoryClient;
    }

    public async Task<Guid> PlaceOrderAsync(OrderRequest request, CancellationToken cancellationToken)
    {
        var orderId = Guid.NewGuid();
        await _connection.ExecuteAsync(
            "INSERT INTO orders (id, customer_id, total_cents) VALUES (@Id, @CustomerId, @TotalCents)",
            new { Id = orderId, request.CustomerId, request.TotalCents });
        await _inventoryClient.ReserveAsync(request.Sku, request.Quantity, cancellationToken);
        return orderId;
    }
}
