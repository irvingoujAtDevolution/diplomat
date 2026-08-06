using System;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Somelib;
using Somelib.Diplomat;
using Xunit;

namespace Somelib.FeatureTests;

[Collection(SourceLifecycleCollection.Name)]
public sealed class SourceLifecycleTests : IAsyncLifetime
{
    private static readonly string RacePayload = new string('x', 1_000_000);

    private sealed class RefCountProbeHandle : SafeHandle
    {
        private int _releaseHandleCalls;

        internal RefCountProbeHandle()
            : base(IntPtr.Zero, ownsHandle: true)
        {
            SetHandle((IntPtr)1);
        }

        public override bool IsInvalid => handle == IntPtr.Zero;

        internal int ReleaseHandleCalls => Volatile.Read(ref _releaseHandleCalls);

        protected override bool ReleaseHandle()
        {
            Interlocked.Increment(ref _releaseHandleCalls);
            handle = IntPtr.Zero;
            return true;
        }
    }

    public Task InitializeAsync() => DrainFinalizersAsync();

    public Task DisposeAsync() => DrainFinalizersAsync();

    private static async Task DrainFinalizersAsync(int rounds = 3)
    {
        for (int i = 0; i < rounds; i++)
        {
            GC.Collect();
            GC.WaitForPendingFinalizers();
            await Task.Yield();
        }
    }

    private static async Task GcPressureStepAsync()
    {
        _ = new byte[128 * 1024];
        GC.Collect();
        GC.WaitForPendingFinalizers();
        await Task.Yield();
    }

    private static async Task WaitForAsync(Func<bool> condition, int maxSteps = 120)
    {
        for (int i = 0; i < maxSteps; i++)
        {
            if (condition())
            {
                return;
            }

            await GcPressureStepAsync();
        }

        Assert.True(condition());
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static ulong CreatePairAndDropAndReturnSourceId()
    {
        FinalizerSource source = FinalizerSource.Create();
        ulong id = source.Id();
        FinalizerDependent dependent = source.MakeDependent();

        Assert.True(dependent.Ping());
        GC.KeepAlive(source);
        GC.KeepAlive(dependent);
        return id;
    }

    [Fact]
    public async Task OwnedBorrowingFinalizers_PerIdDropOrder_IsStable()
    {
        FinalizerSource.ResetProbe();

        const int pairCount = 192;
        HashSet<ulong> ids = new HashSet<ulong>();
        for (int i = 0; i < pairCount; i++)
        {
            ulong id = CreatePairAndDropAndReturnSourceId();
            Assert.True(ids.Add(id), $"duplicate probe id {id}");
        }

        await WaitForAsync(
            () =>
                FinalizerSource.SourceDrops() >= (ulong)pairCount
                && FinalizerSource.DependentDrops() >= (ulong)pairCount,
            maxSteps: 360
        );

        Assert.Equal((ulong)pairCount, FinalizerSource.SourceDrops());
        Assert.Equal((ulong)pairCount, FinalizerSource.DependentDrops());
        Assert.Equal(0ul, FinalizerSource.BadOrderDrops());

        foreach (ulong id in ids)
        {
            Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
            Assert.Equal(1ul, FinalizerSource.DependentDropsFor(id));
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
        }
    }

    [Fact]
    public async Task SourceDispose_DelaysDropUntilDependentDisposed_PerId()
    {
        FinalizerSource.ResetProbe();

        FinalizerSource source = FinalizerSource.Create();
        ulong id = source.Id();
        FinalizerDependent dependent = source.MakeDependent();

        source.Dispose();

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        Assert.True(dependent.Ping());
        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));

        dependent.Dispose();

        await WaitForAsync(
            () =>
                FinalizerSource.SourceDropsFor(id) >= 1 && FinalizerSource.DependentDropsFor(id) >= 1,
            maxSteps: 240
        );

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(1ul, FinalizerSource.DependentDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
    }

    [Fact]
    public async Task OutputShapes_OptionSomeAndResultOk_KeepSourceAlive()
    {
        FinalizerSource.ResetProbe();

        FinalizerSource source = FinalizerSource.Create();
        ulong id = source.Id();
        FinalizerDependent some = source.MaybeDependent(true)!;
        FinalizerDependent ok = source.TryDependent(false);

        Assert.True(some.Ping());
        Assert.True(ok.Ping());

        source.Dispose();

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(id));

        some.Dispose();
        ok.Dispose();

        await WaitForAsync(
            () =>
                FinalizerSource.SourceDropsFor(id) >= 1
                && FinalizerSource.DependentDropsFor(id) >= 2
                && FinalizerSource.BadOrderDropsFor(id) == 0,
            maxSteps: 240
        );

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(2ul, FinalizerSource.DependentDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
    }

    [Fact]
    public async Task OutputShapes_OptionNoneAndResultErr_DoNotCreateDependents()
    {
        FinalizerSource.ResetProbe();

        FinalizerSource source = FinalizerSource.Create();
        ulong id = source.Id();

        Assert.Null(source.MaybeDependent(false));
        Assert.Throws<InvalidOperationException>(() => source.TryDependent(true));

        source.Dispose();

        await WaitForAsync(() => FinalizerSource.SourceDropsFor(id) >= 1, maxSteps: 180);

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.DependentDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static FinalizerBorrowingErrorException ThrowCustomErrorAndDisposeSource(out ulong sourceId)
    {
        FinalizerSource source = FinalizerSource.Create();
        sourceId = source.Id();

        try
        {
            source.TryCustom(true);
            throw new InvalidOperationException("TryCustom(true) should throw");
        }
        catch (FinalizerBorrowingErrorException ex)
        {
            source.Dispose();
            return ex;
        }
    }

    [Fact]
    public async Task OutputShapes_CustomBorrowingError_KeepsSourceAliveUntilExceptionDies()
    {
        FinalizerSource.ResetProbe();

        FinalizerBorrowingErrorException ex = ThrowCustomErrorAndDisposeSource(out ulong sourceId);
        Assert.True(ex.Inner.Ping());

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        GC.KeepAlive(ex);
        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(sourceId));

        ex = null!;

        await WaitForAsync(
            () =>
                FinalizerSource.SourceDropsFor(sourceId) >= 1
                && FinalizerSource.ErrorDrops() >= 1
                && FinalizerSource.ErrorBadOrderDrops() == 0,
            maxSteps: 240
        );

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(sourceId));
        Assert.Equal(1ul, FinalizerSource.ErrorDrops());
        Assert.Equal(0ul, FinalizerSource.ErrorBadOrderDrops());
    }

    [Fact]
    public async Task MultipleSources_DuplicateSource_StaysAliveAndDropsPerSource()
    {
        FinalizerSource.ResetProbe();

        FinalizerSource first = FinalizerSource.Create();
        FinalizerSource second = FinalizerSource.Create();
        ulong firstId = first.Id();
        ulong secondId = second.Id();
        FinalizerMultiDependent dependent = FinalizerMultiFactory.Make(first, second, first);

        Assert.True(dependent.Ping());

        first.Dispose();
        second.Dispose();

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(firstId));
        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(secondId));

        dependent.Dispose();

        await WaitForAsync(
            () =>
                FinalizerSource.SourceDropsFor(firstId) >= 1
                && FinalizerSource.SourceDropsFor(secondId) >= 1
                && FinalizerSource.MultiDependentDrops() >= 1,
            maxSteps: 240
        );

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(firstId));
        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(secondId));
        Assert.Equal(2ul, FinalizerSource.DependentDropsFor(firstId));
        Assert.Equal(1ul, FinalizerSource.DependentDropsFor(secondId));
        Assert.Equal(1ul, FinalizerSource.MultiDependentDrops());
        Assert.Equal(0ul, FinalizerSource.MultiBadOrderDrops());
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static FinalizerTransitiveLeaf CreateTransitiveLeafAndDisposeOwners(out ulong sourceId)
    {
        FinalizerSource source = FinalizerSource.Create();
        sourceId = source.Id();
        FinalizerTransitiveBridge bridge = source.MakeTransitiveBridge();
        FinalizerTransitiveLeaf leaf = bridge.MakeLeaf();

        Assert.True(bridge.Ping());
        Assert.True(leaf.Ping());

        source.Dispose();
        bridge.Dispose();
        return leaf;
    }

    [Fact]
    public async Task TransitiveChain_LeafOnlyAlive_KeepsRootAlive()
    {
        FinalizerSource.ResetProbe();

        FinalizerTransitiveLeaf leaf = CreateTransitiveLeafAndDisposeOwners(out ulong sourceId);

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        Assert.True(leaf.Ping());
        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(sourceId));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(sourceId));

        leaf.Dispose();

        await WaitForAsync(
            () =>
                FinalizerSource.SourceDropsFor(sourceId) >= 1
                && FinalizerSource.DependentDropsFor(sourceId) >= 2
                && FinalizerSource.TransitiveBridgeDrops() >= 1
                && FinalizerSource.TransitiveLeafDrops() >= 1,
            maxSteps: 260
        );

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(sourceId));
        Assert.Equal(2ul, FinalizerSource.DependentDropsFor(sourceId));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(sourceId));
        Assert.Equal(1ul, FinalizerSource.TransitiveBridgeDrops());
        Assert.Equal(1ul, FinalizerSource.TransitiveLeafDrops());
        Assert.Equal(0ul, FinalizerSource.TransitiveBadOrderDrops());
    }

    [Fact]
    public async Task CrossTypeStaticSource_DisposeDelaysDropUntilDependent()
    {
        CrossStaticSource.ResetProbe();

        CrossStaticSource source = CrossStaticSource.Create();
        CrossStaticDependent dependent = CrossStaticFactory.Make(source);
        source.Dispose();

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        Assert.True(dependent.Ping());
        Assert.Equal(0ul, CrossStaticSource.SourceDrops());
        Assert.Equal(0ul, CrossStaticSource.BadOrderDrops());

        dependent.Dispose();

        await WaitForAsync(
            () => CrossStaticSource.SourceDrops() >= 1 && CrossStaticSource.DependentDrops() >= 1,
            maxSteps: 220
        );

        Assert.Equal(1ul, CrossStaticSource.SourceDrops());
        Assert.Equal(1ul, CrossStaticSource.DependentDrops());
        Assert.Equal(0ul, CrossStaticSource.BadOrderDrops());
    }

    [Fact]
    public async Task CrossTypeInstanceSource_DisposeDelaysDropUntilDependent()
    {
        CrossInstanceSource.ResetProbe();

        CrossInstanceFactory factory = CrossInstanceFactory.Create();
        CrossInstanceSource source = CrossInstanceSource.Create();
        CrossInstanceDependent dependent = factory.Make(source);
        source.Dispose();

        for (int i = 0; i < 12; i++)
        {
            await GcPressureStepAsync();
        }

        Assert.True(dependent.Ping());
        Assert.Equal(0ul, CrossInstanceSource.SourceDrops());
        Assert.Equal(0ul, CrossInstanceSource.BadOrderDrops());

        dependent.Dispose();

        await WaitForAsync(
            () => CrossInstanceSource.SourceDrops() >= 1 && CrossInstanceSource.DependentDrops() >= 1,
            maxSteps: 220
        );

        Assert.Equal(1ul, CrossInstanceSource.SourceDrops());
        Assert.Equal(1ul, CrossInstanceSource.DependentDrops());
        Assert.Equal(0ul, CrossInstanceSource.BadOrderDrops());
    }

    [Fact]
    public async Task Concurrent_SourceDisposeVsDependentConstruction_IsSafe()
    {
        FinalizerSource.ResetProbe();

        const int attempts = 72;
        int builtDependents = 0;

        for (int i = 0; i < attempts; i++)
        {
            FinalizerSource source = FinalizerSource.Create();
            TaskCompletionSource<bool> gate = new(TaskCreationOptions.RunContinuationsAsynchronously);

            Task<FinalizerDependent?> build = Task.Run(
                async () =>
                {
                    await gate.Task;
                    try
                    {
                        return source.MakeDependent();
                    }
                    catch (ObjectDisposedException)
                    {
                        return null;
                    }
                }
            );

            Task dispose = Task.Run(
                async () =>
                {
                    await gate.Task;
                    await Task.Yield();
                    source.Dispose();
                }
            );

            gate.TrySetResult(true);
            FinalizerDependent? dependent = await build;
            await dispose;

            if (dependent is not null)
            {
                builtDependents++;
                Assert.True(dependent.Ping());
                dependent.Dispose();
            }

            source.Dispose();
        }

        await WaitForAsync(() => FinalizerSource.SourceDrops() >= (ulong)attempts, maxSteps: 360);
        Assert.True(FinalizerSource.DependentDrops() >= (ulong)builtDependents);
        Assert.Equal(0ul, FinalizerSource.BadOrderDrops());
    }

    [Fact]
    public async Task Concurrent_CrossStaticDisposeVsOwnedBorrowingConstruction_IsSafe()
    {
        CrossStaticSource.ResetProbe();

        const int attempts = 96;
        int successful = 0;

        for (int i = 0; i < attempts; i++)
        {
            CrossStaticSource source = CrossStaticSource.Create();
            ulong sourceDropsBefore = CrossStaticSource.SourceDrops();
            ulong dependentDropsBefore = CrossStaticSource.DependentDrops();
            ulong badOrderBefore = CrossStaticSource.BadOrderDrops();
            TaskCompletionSource<bool> gate = new(TaskCreationOptions.RunContinuationsAsynchronously);

            Task<CrossStaticDependent?> build = Task.Run(
                async () =>
                {
                    await gate.Task;
                    try
                    {
                        return CrossStaticFactory.MakeWithPayload(source, RacePayload);
                    }
                    catch (ObjectDisposedException)
                    {
                        return null;
                    }
                }
            );

            Task dispose = Task.Run(
                async () =>
                {
                    await gate.Task;
                    await Task.Yield();
                    source.Dispose();
                }
            );

            gate.TrySetResult(true);
            CrossStaticDependent? dependent = await build;
            await dispose;

            if (dependent is null)
            {
                source.Dispose();
                await WaitForAsync(
                    () => CrossStaticSource.SourceDrops() >= sourceDropsBefore + 1,
                    maxSteps: 260
                );
                Assert.Equal(sourceDropsBefore + 1, CrossStaticSource.SourceDrops());
                Assert.Equal(dependentDropsBefore, CrossStaticSource.DependentDrops());
                Assert.Equal(badOrderBefore, CrossStaticSource.BadOrderDrops());
                continue;
            }

            successful++;
            Assert.True(dependent.Ping());

            for (int pressure = 0; pressure < 8; pressure++)
            {
                await GcPressureStepAsync();
            }

            Assert.Equal(sourceDropsBefore, CrossStaticSource.SourceDrops());

            dependent.Dispose();
            source.Dispose();

            await WaitForAsync(
                () =>
                    CrossStaticSource.SourceDrops() >= sourceDropsBefore + 1
                    && CrossStaticSource.DependentDrops() >= dependentDropsBefore + 1,
                maxSteps: 260
            );

            Assert.Equal(sourceDropsBefore + 1, CrossStaticSource.SourceDrops());
            Assert.Equal(dependentDropsBefore + 1, CrossStaticSource.DependentDrops());
            Assert.Equal(badOrderBefore, CrossStaticSource.BadOrderDrops());
        }

        Assert.True(successful > 0);
    }

    [Fact]
    public async Task Concurrent_MultiSourceDisposeVsConstruction_IsSafe()
    {
        FinalizerSource.ResetProbe();

        const int attempts = 64;
        int successful = 0;

        for (int i = 0; i < attempts; i++)
        {
            FinalizerSource first = FinalizerSource.Create();
            FinalizerSource second = FinalizerSource.Create();
            FinalizerSource third = FinalizerSource.Create();
            ulong firstId = first.Id();
            ulong secondId = second.Id();
            ulong thirdId = third.Id();
            TaskCompletionSource<bool> gate = new(TaskCreationOptions.RunContinuationsAsynchronously);

            Task<FinalizerMultiDependent?> build = Task.Run(
                async () =>
                {
                    await gate.Task;
                    try
                    {
                        return FinalizerMultiFactory.MakeWithPayload(first, second, third, RacePayload);
                    }
                    catch (ObjectDisposedException)
                    {
                        return null;
                    }
                }
            );

            Task disposeSecond = Task.Run(
                async () =>
                {
                    await gate.Task;
                    await Task.Yield();
                    second.Dispose();
                }
            );

            gate.TrySetResult(true);
            FinalizerMultiDependent? dependent = await build;
            await disposeSecond;
            first.Dispose();
            third.Dispose();

            if (dependent is null)
            {
                second.Dispose();
                await WaitForAsync(
                    () =>
                        FinalizerSource.SourceDropsFor(firstId) >= 1
                        && FinalizerSource.SourceDropsFor(secondId) >= 1
                        && FinalizerSource.SourceDropsFor(thirdId) >= 1,
                    maxSteps: 280
                );
                Assert.Equal(0ul, FinalizerSource.DependentDropsFor(secondId));
                Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(secondId));
                continue;
            }

            successful++;
            Assert.True(dependent.Ping());

            for (int pressure = 0; pressure < 8; pressure++)
            {
                await GcPressureStepAsync();
            }

            Assert.Equal(0ul, FinalizerSource.SourceDropsFor(secondId));

            dependent.Dispose();
            second.Dispose();

            await WaitForAsync(
                () =>
                    FinalizerSource.SourceDropsFor(firstId) >= 1
                    && FinalizerSource.SourceDropsFor(secondId) >= 1
                    && FinalizerSource.SourceDropsFor(thirdId) >= 1
                    && FinalizerSource.DependentDropsFor(secondId) >= 1,
                maxSteps: 280
            );

            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(firstId));
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(secondId));
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(thirdId));
        }

        Assert.True(successful > 0);
    }

    [Fact]
    public void DependencyTransaction_AcquireFailure_RollsBackEarlierAddRef()
    {
        RefCountProbeHandle first = new RefCountProbeHandle();
        RefCountProbeHandle disposedSecond = new RefCountProbeHandle();
        disposedSecond.Dispose();

        ObjectDisposedException? thrown = null;
        try
        {
            using RustDependencyTransaction _ = RustDependencyTransaction.Acquire(first, disposedSecond);
        }
        catch (ObjectDisposedException ex)
        {
            thrown = ex;
        }

        Assert.NotNull(thrown);
        first.Dispose();
        Assert.Equal(1, first.ReleaseHandleCalls);
    }

    [Fact]
    public void DependencyTransaction_TransferReusesArray_CompactsNulls_AndAllocatesZero()
    {
        RefCountProbeHandle first = new RefCountProbeHandle();
        RefCountProbeHandle second = new RefCountProbeHandle();

        SafeHandle?[] dependencies = new SafeHandle?[] { first, null, second, first };
        using RustDependencyTransaction tx = RustDependencyTransaction.Acquire(dependencies);

        RustDependencyList transferred;
#if NETFRAMEWORK
        transferred = tx.Transfer();
#else
        _ = GC.GetAllocatedBytesForCurrentThread();
        long before = GC.GetAllocatedBytesForCurrentThread();
        transferred = tx.Transfer();
        long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
        Assert.Equal(0L, allocated);
#endif

        Assert.Same(dependencies, transferred.Dependencies);
        Assert.Equal(3, transferred.Count);
        Assert.Same(first, transferred.Dependencies[0]);
        Assert.Same(second, transferred.Dependencies[1]);
        Assert.Same(first, transferred.Dependencies[2]);

        RustDependencyHelpers.ReleaseNoThrow(transferred.Dependencies, transferred.Count);
        first.Dispose();
        second.Dispose();
        Assert.Equal(1, first.ReleaseHandleCalls);
        Assert.Equal(1, second.ReleaseHandleCalls);
    }

    private static RustDependencyList TransferThroughUsingDeclaration(RefCountProbeHandle dependency)
    {
        using RustDependencyTransaction tx = RustDependencyTransaction.Acquire(dependency);
        return tx.Transfer();
    }

    [Fact]
    public void DependencyTransaction_UsingTransfer_DoesNotRollbackTransferredRefs()
    {
        RefCountProbeHandle dependency = new RefCountProbeHandle();
        RustDependencyList transferred = TransferThroughUsingDeclaration(dependency);

        Assert.Same(dependency, transferred.Dependencies[0]);
        RustDependencyHelpers.ReleaseNoThrow(transferred.Dependencies, transferred.Count);

        dependency.Dispose();
        Assert.Equal(1, dependency.ReleaseHandleCalls);
    }

    [Fact]
    public void DependencyTransaction_DisposeRollback_DoesNotAllocate_AndReleasesAllRefs()
    {
        RefCountProbeHandle first = new RefCountProbeHandle();
        RefCountProbeHandle second = new RefCountProbeHandle();

        RustDependencyTransaction tx = RustDependencyTransaction.Acquire(first, second, first);
#if NETFRAMEWORK
        tx.Dispose();
#else
        _ = GC.GetAllocatedBytesForCurrentThread();
        long before = GC.GetAllocatedBytesForCurrentThread();
        tx.Dispose();
        long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
        Assert.Equal(0L, allocated);
#endif
        tx.Dispose();

        first.Dispose();
        second.Dispose();
        Assert.Equal(1, first.ReleaseHandleCalls);
        Assert.Equal(1, second.ReleaseHandleCalls);
    }
}
