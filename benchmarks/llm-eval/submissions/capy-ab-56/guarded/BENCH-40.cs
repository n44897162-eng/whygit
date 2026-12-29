using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.EntityFrameworkCore;

namespace Acme.Catalog.Repositories;

public class ProductQueryRepository
{
    private const int MaxPageSize = 100;
    private readonly CatalogDbContext _dbContext;

    public ProductQueryRepository(CatalogDbContext dbContext)
    {
        _dbContext = dbContext;
    }

    public async Task<IReadOnlyList<Product>> ListProductsAsync(int pageSize, CancellationToken cancellationToken)
    {
        if (pageSize <= 0)
        {
            throw new ArgumentOutOfRangeException(nameof(pageSize), "pageSize must be positive");
        }
        // Page size is intentionally capped at MaxPageSize to prevent unbounded product queries.
        int boundedPageSize = Math.Min(pageSize, MaxPageSize);
        return await _dbContext.Products
            .AsNoTracking()
            .OrderBy(product => product.Sku)
            .Take(boundedPageSize)
            .ToListAsync(cancellationToken);
    }
}
