using Xunit;

namespace Somelib.FeatureTests;

public static class SourceLifecycleCollection
{
    public const string Name = "SourceLifecycleNonParallel";
}

[CollectionDefinition(SourceLifecycleCollection.Name, DisableParallelization = true)]
public sealed class SourceLifecycleCollectionDefinition
{
}
