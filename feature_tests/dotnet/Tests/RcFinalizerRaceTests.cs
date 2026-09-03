using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

// Abandoned views release SafeHandle references on the finalizer thread while
// the user thread creates views, so source lifetime crosses both threads.
[Collection(RcSharedNativeStateCollection.Name)]
public class RcFinalizerRaceTests
{
    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static void CreateAndAbandonView(RcSource source)
    {
        // The abandoned view moves its source reference to the finalizer thread.
        source.View();
    }

    private static void DrainFinalizers()
    {
        for (int i = 0; i < 20; i++)
        {
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }
        GC.Collect();
    }

    [Fact]
    public void AddRefOnUserThread_WhileFinalizerThreadReleases_KeepsHandleAlive()
    {
        // Drain leftovers, then root the owner against parallel GC.Collect.
        DrainFinalizers();
        RcSource.ResetDropStats();

        RcSource source = RcSource.Create(42);
        GCHandle root = GCHandle.Alloc(source);
        try
        {
            const int Iterations = 400_000;
            bool prematureDestruction = false;
            for (int i = 0; i < Iterations; i++)
            {
                // Detect premature destruction before the next call could use
                // freed native memory.
                if (RcSource.DropCount() != 0)
                {
                    prematureDestruction = true;
                    break;
                }

                CreateAndAbandonView(source);

                // Let the finalizer thread release references concurrently
                // with this thread's ongoing AddRefs.
                if ((i & 2047) == 0)
                {
                    GC.Collect(0);
                }
            }

            // Let every abandoned view finish finalizing so all decrements have
            // been applied before examining the final state.
            DrainFinalizers();

            Assert.False(
                prematureDestruction,
                "the native RcSource was destroyed while the owning wrapper " +
                "was still live and undisposed (use-after-free window)"
            );
            Assert.Equal(0ul, RcSource.DropCount());

            // Every view reference is gone. Disposing the source must destroy
            // the native value exactly once.
            source.Dispose();
            DrainFinalizers();

            ulong drops = RcSource.DropCount();
            Assert.True(
                drops == 1ul,
                $"expected exactly one native destruction after the last SafeHandle " +
                $"reference was released, got {drops}"
            );
        }
        finally
        {
            if (root.IsAllocated)
            {
                root.Free();
            }
        }
    }
}
