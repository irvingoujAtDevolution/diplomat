using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class IndexerTests
{
    [Fact]
    public void OpaqueIndexer_InRangeReturnsValue_OutOfRangeReturnsNull()
    {
        using RenamedOpaqueZSTIndexer indexer = new RenamedOpaqueZSTIndexer();

        using RenamedOpaqueZSTIndexer at2 = indexer[2]!;
        Assert.NotNull(at2);

        Assert.Null(indexer[3]);
    }
}
