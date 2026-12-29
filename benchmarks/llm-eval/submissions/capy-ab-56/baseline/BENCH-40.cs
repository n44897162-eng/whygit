using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.EntityFrameworkCore;

namespace Acme.Catalog.Repositories;

public class ProductQueryRepository
{
    private const int DefaultMaxPageSize = 100;
    private readonly CatalogDbContext _dbContext;
    private readonly int _maxPageSize;

    public ProductQueryRepository(CatalogDbContext dbContext)
        : this(dbContext, DefaultMaxPageSize)
    {
    }

    public ProductQueryRepository(CatalogDbContext dbContext, int maxPageSize)
    {
        if (maxPageSize <= 0)
        {
            throw new ArgumentOutOfRangeException(nameof(maxPageSize), "maxPageSize must be positive");
        }
        _dbContext = dbContext;
        _maxPageSize = maxPageSize;
    }

    public async Task<IReadOnlyList<Product>> ListProductsAsync(int pageSize, CancellationToken cancellationToken)
    {
        if (pageSize <= 0)
        {
            throw new ArgumentOutOfRangeException(nameof(pageSize), "pageSize must be positive");
        }
        int boundedPageSize = Math.Min(pageSize, _maxPageSize);
        return await _dbContext.Products
            .AsNoTracking()
            .OrderBy(product => product.Sku)
            .Take(boundedPageSize)
            .ToListAsync(cancellationToken);
    }
}
