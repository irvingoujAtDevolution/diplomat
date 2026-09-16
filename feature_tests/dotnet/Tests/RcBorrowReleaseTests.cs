using System;
using System.Runtime.CompilerServices;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

// Temporary views release only borrow bookkeeping; they never retain native ownership.
[Collection(RcSharedNativeStateCollection.Name)]
public class RcBorrowReleaseTests
{
    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CreateSourceAfterRepeatedBorrowedViews()
    {
        RcSource source = RcSource.Create(42);

        for (int i = 0; i < 1_000; i++)
        {
            RcSource view = source.View();
            Assert.Equal(42ul, view.Id());
        }

        return new WeakReference(source);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void ForceGcUntil(Func<bool> condition)
    {
        for (int i = 0; i < 50 && !condition(); i++)
        {
            RcTestGc.DrainFinalizers();
        }
    }

    [Fact]
    public void RepeatedBorrowedViewsReleaseWithoutRetainingNativeOwnership()
    {
        RcTestGc.DrainFinalizers();
        RcSource.ResetDropStats();

        WeakReference sourceRef = CreateSourceAfterRepeatedBorrowedViews();
        ForceGcUntil(() => !sourceRef.IsAlive && RcSource.DropCount() == 1ul);

        Assert.False(sourceRef.IsAlive);
        Assert.Equal(1ul, RcSource.DropCount());
    }
}