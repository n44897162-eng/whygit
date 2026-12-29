using System.IO;
using System.Threading;
using System.Threading.Tasks;

namespace Acme.Reporting.Workers;

public class ReportExportWorker
{
    private readonly IBlobClient _blobClient;
    private readonly IReportRepository _repository;

    public ReportExportWorker(IBlobClient blobClient, IReportRepository repository)
    {
        _blobClient = blobClient;
        _repository = repository;
    }

    public async Task ExportReportAsync(string reportId, Stream destination, CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        // Propagate cancellationToken so aborted exports stop consuming worker threads and storage bandwidth.
        await _blobClient.DownloadToAsync(destination, cancellationToken);
        await _repository.StreamRowsAsync(reportId, destination, cancellationToken);
        await destination.FlushAsync(cancellationToken);
    }
}
