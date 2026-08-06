using System;
using System.Buffers;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Somelib;
using Somelib.Diplomat;
using Xunit;

namespace Somelib.FeatureTests;

[Collection(SourceLifecycleCollection.Name)]
public class SourceLifecycleTests
{
    private static byte[] Utf8(string s) => Encoding.UTF8.GetBytes(s);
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

    private sealed class NullPointerMemoryManager : MemoryManager<byte>
    {
        private readonly byte[] _buffer = Array.Empty<byte>();
        private int _unpinCalls;

        internal int UnpinCalls => Volatile.Read(ref _unpinCalls);

        public override Span<byte> GetSpan() => _buffer;

        public override unsafe MemoryHandle Pin(int elementIndex = 0)
        {
            if (elementIndex != 0)
            {
                throw new ArgumentOutOfRangeException(nameof(elementIndex));
            }

            return new MemoryHandle(null, default, this);
        }

        public override void Unpin()
        {
            Interlocked.Increment(ref _unpinCalls);
        }

        protected override void Dispose(bool disposing)
        {
        }
    }

    private static string Utf8String(ReadOnlySpan<byte> span) =>
#if NETFRAMEWORK
        Encoding.UTF8.GetString(span.ToArray());
#else
        Encoding.UTF8.GetString(span);
#endif

    private static void DrainFinalizers()
    {
        for (int i = 0; i < 3; i++)
        {
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }
    }

    private static void GcPressureStep()
    {
        _ = new byte[128 * 1024];
        GC.Collect();
        GC.WaitForPendingFinalizers();
    }

    private static void WaitFor(Func<bool> condition, int maxSteps = 120)
    {
        for (int i = 0; i < maxSteps; i++)
        {
            if (condition())
            {
                return;
            }
            GcPressureStep();
        }

        Assert.True(condition());
    }

    private static void RunWithGcPressure(Action action)
    {
        using CancellationTokenSource cts = new CancellationTokenSource();
        Task pressure = Task.Run(
            () =>
            {
                while (!cts.IsCancellationRequested)
                {
                    GcPressureStep();
                    Thread.Yield();
                }
            }
        );

        try
        {
            action();
        }
        finally
        {
            cts.Cancel();
            Assert.True(pressure.Wait(TimeSpan.FromSeconds(5)));
        }
    }

    [Fact]
    public void OpaqueWrappers_AllImplementIDisposable()
    {
        Assert.Contains(typeof(IDisposable), typeof(MyString).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(OpaqueThinVec).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(OpaqueThinIter).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(OpaqueThin).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(FinalizerSource).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(FinalizerDependent).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(CrossStaticSource).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(CrossStaticDependent).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(CrossInstanceSource).GetInterfaces());
        Assert.Contains(typeof(IDisposable), typeof(CrossInstanceDependent).GetInterfaces());
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static ulong MakePairAndDropBothAndReturnSourceId()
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
    public void OwnedBorrowingFinalizers_DoNotDropSourceBeforeDependent()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        const int pairCount = 256;
        HashSet<ulong> sourceIds = new HashSet<ulong>();
        for (int i = 0; i < pairCount; i++)
        {
            ulong id = MakePairAndDropBothAndReturnSourceId();
            Assert.True(sourceIds.Add(id), $"duplicate probe id {id}");
        }

        WaitFor(
            () =>
                FinalizerSource.DependentDrops() >= (ulong)pairCount
                && FinalizerSource.SourceDrops() >= (ulong)pairCount,
            maxSteps: 300
        );

        ulong sourceDrops = FinalizerSource.SourceDrops();
        ulong dependentDrops = FinalizerSource.DependentDrops();
        ulong badOrderDrops = FinalizerSource.BadOrderDrops();

        Assert.Equal((ulong)pairCount, sourceDrops);
        Assert.Equal((ulong)pairCount, dependentDrops);
        Assert.Equal(0ul, badOrderDrops);

        foreach (ulong id in sourceIds)
        {
            Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
            Assert.Equal(1ul, FinalizerSource.DependentDropsFor(id));
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
        }
    }

    [Fact]
    public void SourceDispose_ExistingDependentStaysUsable_AndDropIsDelayed()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        FinalizerSource source = FinalizerSource.Create();
        FinalizerDependent dependent = source.MakeDependent();
        ulong id = source.Id();
        Assert.True(dependent.Ping());

        source.Dispose();
        source = null!;

        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        Assert.True(dependent.Ping());
        Assert.Equal(0ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));

        dependent.Dispose();
        dependent = null!;

        WaitFor(
            () =>
                FinalizerSource.SourceDropsFor(id) >= 1
                && FinalizerSource.DependentDropsFor(id) >= 1
        );

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(1ul, FinalizerSource.DependentDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
    }

    [Fact]
    public void DisposedSource_CannotCreateNewDependent()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        FinalizerSource source = FinalizerSource.Create();
        ulong id = source.Id();

        source.Dispose();
        source.Dispose();
        Assert.Throws<ObjectDisposedException>(() => source.MakeDependent());
        source = null!;

        WaitFor(() => FinalizerSource.SourceDropsFor(id) >= 1);

        Assert.Equal(1ul, FinalizerSource.SourceDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.DependentDropsFor(id));
        Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(id));
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static DiplomatBorrowedSpan<byte> BorrowSpanAndDisposeOwner()
    {
        MyString source = MyString.New(Utf8("borrowed span source"));
        DiplomatBorrowedSpan<byte> span = source.Borrow();
        source.Dispose();
        return span;
    }

    [Fact]
    public void BorrowedSpan_CopyKeepsSourceAliveUntilLastCopyDies()
    {
        DrainFinalizers();
        MyString.ResetDropProbe();

        DiplomatBorrowedSpan<byte> original = BorrowSpanAndDisposeOwner();
        DiplomatBorrowedSpan<byte> survivingCopy = original;
        original = default;

        for (int i = 0; i < 8; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, MyString.DropCount());

        string decoded = "";
        survivingCopy.WithSpan(span => decoded = Utf8String(span));
        Assert.Equal("borrowed span source", decoded);

        survivingCopy = default;
        WaitFor(() => MyString.DropCount() >= 1, maxSteps: 80);

        Assert.Equal(1ul, MyString.DropCount());
    }

    [Fact]
    public void DisposedSource_CannotCreateNewBorrowedSpan()
    {
        MyString source = MyString.New(Utf8("cannot borrow"));
        source.Dispose();

        Assert.Throws<ObjectDisposedException>(() => source.Borrow());
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static OpaqueThin BorrowOpaqueAndDisposeOwner()
    {
        OpaqueThinVec source = OpaqueThinVec.CreateSingle(77, 9.5f, Utf8("opaque view source"));
        OpaqueThin view = source.First!;
        source.Dispose();
        return view;
    }

    [Fact]
    public void BorrowedOpaque_DisposingViewDoesNotDisposeSourceCapability()
    {
        OpaqueThinVec source = OpaqueThinVec.CreateSingle(7, 1.5f, Utf8("shared"));
        OpaqueThin view = source.First!;

        view.Dispose();
        view.Dispose();

        Assert.Equal((nuint)1, source.Len());
        using OpaqueThin again = source.First!;
        Assert.Equal(7, again.A);

        source.Dispose();
    }

    [Fact]
    public void BorrowedOpaque_KeepsSourceAliveUntilViewDies()
    {
        DrainFinalizers();
        OpaqueThinVec.ResetDropProbe();

        OpaqueThin view = BorrowOpaqueAndDisposeOwner();

        for (int i = 0; i < 8; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, OpaqueThinVec.DropCount());
        Assert.Equal(77, view.A);
        Assert.Equal("opaque view source", view.C);

        view.Dispose();
        WaitFor(() => OpaqueThinVec.DropCount() >= 1, maxSteps: 80);

        Assert.Equal(1ul, OpaqueThinVec.DropCount());
    }

    [Fact]
    public void DisposedSource_CannotCreateNewBorrowedOpaque()
    {
        OpaqueThinVec source = OpaqueThinVec.CreateSingle(5, 2.0f, Utf8("x"));
        source.Dispose();
        Assert.Throws<ObjectDisposedException>(() => source.First);
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static OpaqueThin BorrowLeafFromTransitiveChain()
    {
        OpaqueThinVec source = OpaqueThinVec.CreateSingle(91, 4.25f, Utf8("chain-root"));
        OpaqueThinIter iter = source.Iter();
        OpaqueThin leaf = iter.Next()!;
        source.Dispose();
        iter.Dispose();
        return leaf;
    }

    [Fact]
    public void TransitiveBorrowChain_OnlyLeafAlive_StillKeepsRootAlive()
    {
        DrainFinalizers();
        OpaqueThinVec.ResetDropProbe();

        OpaqueThin leaf = BorrowLeafFromTransitiveChain();

        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, OpaqueThinVec.DropCount());
        Assert.Equal(0ul, OpaqueThinVec.IterDropCount());
        Assert.Equal(91, leaf.A);
        Assert.Equal("chain-root", leaf.C);

        leaf.Dispose();
        WaitFor(() => OpaqueThinVec.DropCount() >= 1 && OpaqueThinVec.IterDropCount() >= 1);

        Assert.Equal(1ul, OpaqueThinVec.DropCount());
        Assert.Equal(1ul, OpaqueThinVec.IterDropCount());
        Assert.Equal(0ul, OpaqueThinVec.BadOrderDropCount());
    }

    [Fact]
    public void CrossTypeStaticSource_DisposeDelaysDropUntilDependent()
    {
        DrainFinalizers();
        CrossStaticSource.ResetProbe();

        CrossStaticSource source = CrossStaticSource.Create();
        CrossStaticDependent dependent = CrossStaticFactory.Make(source);
        source.Dispose();
        source = null!;

        Assert.True(dependent.Ping());
        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, CrossStaticSource.SourceDrops());
        dependent.Dispose();
        WaitFor(() => CrossStaticSource.SourceDrops() >= 1 && CrossStaticSource.DependentDrops() >= 1);

        Assert.Equal(1ul, CrossStaticSource.SourceDrops());
        Assert.Equal(1ul, CrossStaticSource.DependentDrops());
        Assert.Equal(0ul, CrossStaticSource.BadOrderDrops());
    }

    [Fact]
    public void CrossTypeInstanceSource_DisposeDelaysDropUntilDependent()
    {
        DrainFinalizers();
        CrossInstanceSource.ResetProbe();

        CrossInstanceFactory factory = CrossInstanceFactory.Create();
        CrossInstanceSource source = CrossInstanceSource.Create();
        CrossInstanceDependent dependent = factory.Make(source);
        source.Dispose();
        source = null!;

        Assert.True(dependent.Ping());
        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, CrossInstanceSource.SourceDrops());
        dependent.Dispose();
        WaitFor(
            () => CrossInstanceSource.SourceDrops() >= 1 && CrossInstanceSource.DependentDrops() >= 1
        );

        Assert.Equal(1ul, CrossInstanceSource.SourceDrops());
        Assert.Equal(1ul, CrossInstanceSource.DependentDrops());
        Assert.Equal(0ul, CrossInstanceSource.BadOrderDrops());
    }

    [Fact]
    public void OutputShapes_OptionSome_ResultOk_KeepSourceAlive()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();
        FinalizerSource source = FinalizerSource.Create();

        FinalizerDependent some = source.MaybeDependent(true)!;
        FinalizerDependent ok = source.TryDependent(false);

        Assert.True(some.Ping());
        Assert.True(ok.Ping());

        source.Dispose();
        source = null!;
        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, FinalizerSource.SourceDrops());

        some.Dispose();
        ok.Dispose();
        WaitFor(() => FinalizerSource.SourceDrops() >= 1 && FinalizerSource.DependentDrops() >= 2);

        Assert.Equal(1ul, FinalizerSource.SourceDrops());
        Assert.Equal(2ul, FinalizerSource.DependentDrops());
        Assert.Equal(0ul, FinalizerSource.BadOrderDrops());
    }

    [Fact]
    public void OutputShapes_OptionNone_AndResultErr_DoNotCreatePhantomDependent()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        FinalizerSource source = FinalizerSource.Create();
        Assert.Null(source.MaybeDependent(false));
        Assert.Throws<InvalidOperationException>(() => source.TryDependent(true));

        source.Dispose();
        source = null!;
        WaitFor(() => FinalizerSource.SourceDrops() >= 1);

        Assert.Equal(1ul, FinalizerSource.SourceDrops());
        Assert.Equal(0ul, FinalizerSource.DependentDrops());
        Assert.Equal(0ul, FinalizerSource.BadOrderDrops());
    }

    [MethodImpl(MethodImplOptions.NoInlining
#if !NETFRAMEWORK
        | MethodImplOptions.AggressiveOptimization
#endif
    )]
    private static FinalizerBorrowingErrorException ThrowCustomErrorAndDisposeSource()
    {
        FinalizerSource source = FinalizerSource.Create();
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
    public void OutputShapes_CustomBorrowingError_KeepsSourceAliveUntilExceptionDies()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        FinalizerBorrowingErrorException ex = ThrowCustomErrorAndDisposeSource();
        Assert.True(ex.Inner.Ping());

        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        GC.KeepAlive(ex);
        Assert.Equal(0ul, FinalizerSource.SourceDrops());
        ex = null!;
        WaitFor(() => FinalizerSource.SourceDrops() >= 1 && FinalizerSource.ErrorDrops() >= 1);

        Assert.Equal(1ul, FinalizerSource.SourceDrops());
        Assert.Equal(1ul, FinalizerSource.ErrorDrops());
        Assert.Equal(0ul, FinalizerSource.ErrorBadOrderDrops());
    }

    [Fact]
    public void MultipleSources_DuplicateSource_StaysAliveAndDropsOnceEach()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        FinalizerSource first = FinalizerSource.Create();
        FinalizerSource second = FinalizerSource.Create();
        FinalizerMultiDependent dependent = FinalizerMultiFactory.Make(first, second, first);
        Assert.True(dependent.Ping());

        first.Dispose();
        second.Dispose();
        first = null!;
        second = null!;

        for (int i = 0; i < 12; i++)
        {
            GcPressureStep();
        }

        Assert.Equal(0ul, FinalizerSource.SourceDrops());

        dependent.Dispose();
        dependent = null!;

        WaitFor(
            () => FinalizerSource.SourceDrops() >= 2 && FinalizerSource.MultiDependentDrops() >= 1
        );

        Assert.Equal(2ul, FinalizerSource.SourceDrops());
        Assert.Equal(1ul, FinalizerSource.MultiDependentDrops());
        Assert.Equal(0ul, FinalizerSource.MultiBadOrderDrops());
    }

    [Fact]
    public void NonSource_Dispose_IsDeterministicAndIdempotent()
    {
        Assert.Contains(typeof(IDisposable), typeof(DeterministicDropProbe).GetInterfaces());

        DrainFinalizers();
        DeterministicDropProbe.ResetProbe();

        DeterministicDropProbe probe = DeterministicDropProbe.Create();
        probe.Dispose();
        Assert.Equal(1ul, DeterministicDropProbe.DropCount());

        probe.Dispose();
        Assert.Equal(1ul, DeterministicDropProbe.DropCount());

        probe = null!;
        WaitFor(() => DeterministicDropProbe.DropCount() == 1);
        Assert.Equal(1ul, DeterministicDropProbe.DropCount());
    }

    [Fact]
    public void SourceWithoutBorrowers_DisposeDropsExactlyOnce()
    {
        DrainFinalizers();
        CrossStaticSource.ResetProbe();

        CrossStaticSource source = CrossStaticSource.Create();
        source.Dispose();
        source = null!;

        WaitFor(() => CrossStaticSource.SourceDrops() >= 1);

        Assert.Equal(1ul, CrossStaticSource.SourceDrops());
        Assert.Equal(0ul, CrossStaticSource.DependentDrops());
        Assert.Equal(0ul, CrossStaticSource.BadOrderDrops());
    }

    [Fact]
    public void Concurrent_SourceDisposeVsDependentConstruction_IsSafe()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        const int attempts = 80;
        int builtDependents = 0;

        for (int i = 0; i < attempts; i++)
        {
            FinalizerSource source = FinalizerSource.Create();
            using ManualResetEventSlim go = new ManualResetEventSlim(false);
            Task<FinalizerDependent?> build = Task.Run(
                () =>
                {
                    go.Wait();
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

            go.Set();
            source.Dispose();

            FinalizerDependent? dependent = build.GetAwaiter().GetResult();
            if (dependent is not null)
            {
                builtDependents++;
                Assert.True(dependent.Ping());
                dependent.Dispose();
            }

            source.Dispose();
        }

        WaitFor(() => FinalizerSource.SourceDrops() >= (ulong)attempts, maxSteps: 300);
        Assert.True(FinalizerSource.DependentDrops() >= (ulong)builtDependents);
        Assert.Equal(0ul, FinalizerSource.BadOrderDrops());
    }

    [Fact]
    public void Concurrent_CrossStaticDisposeVsOwnedBorrowingConstruction_IsSafe()
    {
        DrainFinalizers();
        CrossStaticSource.ResetProbe();

        const int attempts = 160;
        int successful = 0;

        for (int i = 0; i < attempts; i++)
        {
            CrossStaticSource source = CrossStaticSource.Create();
            ulong sourceDropsBefore = CrossStaticSource.SourceDrops();
            ulong dependentDropsBefore = CrossStaticSource.DependentDrops();
            ulong badOrderBefore = CrossStaticSource.BadOrderDrops();

            using Barrier start = new Barrier(2);
            Task<CrossStaticDependent?> build = Task.Run(
                () =>
                {
                    start.SignalAndWait();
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
                () =>
                {
                    start.SignalAndWait();
                    Thread.SpinWait(20_000);
                    Thread.Yield();
                    source.Dispose();
                }
            );

            CrossStaticDependent? dependent = build.GetAwaiter().GetResult();
            dispose.GetAwaiter().GetResult();

            if (dependent is null)
            {
                source.Dispose();
                source = null!;
                WaitFor(() => CrossStaticSource.SourceDrops() >= sourceDropsBefore + 1, maxSteps: 300);
                Assert.Equal(sourceDropsBefore + 1, CrossStaticSource.SourceDrops());
                Assert.Equal(dependentDropsBefore, CrossStaticSource.DependentDrops());
                Assert.Equal(badOrderBefore, CrossStaticSource.BadOrderDrops());
                continue;
            }

            successful++;
            Assert.True(dependent.Ping());
            for (int pressure = 0; pressure < 8; pressure++)
            {
                GcPressureStep();
            }
            Assert.Equal(sourceDropsBefore, CrossStaticSource.SourceDrops());

            dependent.Dispose();
            dependent = null!;
            source.Dispose();
            source = null!;

            WaitFor(
                () =>
                    CrossStaticSource.SourceDrops() >= sourceDropsBefore + 1
                    && CrossStaticSource.DependentDrops() >= dependentDropsBefore + 1,
                maxSteps: 300
            );
            Assert.Equal(sourceDropsBefore + 1, CrossStaticSource.SourceDrops());
            Assert.Equal(dependentDropsBefore + 1, CrossStaticSource.DependentDrops());
            Assert.Equal(badOrderBefore, CrossStaticSource.BadOrderDrops());
        }

        Assert.True(successful > 0);
    }

    [Fact]
    public void Concurrent_CrossStaticDisposeVsBorrowedConstruction_IsSafe()
    {
        DrainFinalizers();
        CrossStaticSource.ResetProbe();

        const int attempts = 160;
        int successful = 0;

        for (int i = 0; i < attempts; i++)
        {
            CrossStaticSource source = CrossStaticSource.Create();
            ulong sourceDropsBefore = CrossStaticSource.SourceDrops();
            ulong badOrderBefore = CrossStaticSource.BadOrderDrops();

            using Barrier start = new Barrier(2);
            Task<CrossStaticSource?> build = Task.Run(
                () =>
                {
                    start.SignalAndWait();
                    try
                    {
                        return CrossStaticFactory.ReborrowWithPayload(source, RacePayload);
                    }
                    catch (ObjectDisposedException)
                    {
                        return null;
                    }
                }
            );
            Task dispose = Task.Run(
                () =>
                {
                    start.SignalAndWait();
                    Thread.SpinWait(20_000);
                    Thread.Yield();
                    source.Dispose();
                }
            );

            CrossStaticSource? borrowed = build.GetAwaiter().GetResult();
            dispose.GetAwaiter().GetResult();

            if (borrowed is null)
            {
                source.Dispose();
                source = null!;
                WaitFor(() => CrossStaticSource.SourceDrops() >= sourceDropsBefore + 1, maxSteps: 300);
                Assert.Equal(sourceDropsBefore + 1, CrossStaticSource.SourceDrops());
                Assert.Equal(badOrderBefore, CrossStaticSource.BadOrderDrops());
                continue;
            }

            successful++;
            for (int pressure = 0; pressure < 8; pressure++)
            {
                GcPressureStep();
            }
            Assert.Equal(sourceDropsBefore, CrossStaticSource.SourceDrops());

            borrowed.Dispose();
            borrowed = null;
            source.Dispose();
            source = null!;

            WaitFor(() => CrossStaticSource.SourceDrops() >= sourceDropsBefore + 1, maxSteps: 300);
            Assert.Equal(sourceDropsBefore + 1, CrossStaticSource.SourceDrops());
            Assert.Equal(badOrderBefore, CrossStaticSource.BadOrderDrops());
        }

        Assert.True(successful > 0);
    }

    [Fact]
    public void Concurrent_MultiSourceDisposeVsConstruction_IsSafe()
    {
        DrainFinalizers();
        FinalizerSource.ResetProbe();

        const int attempts = 120;
        int successful = 0;

        for (int i = 0; i < attempts; i++)
        {
            FinalizerSource first = FinalizerSource.Create();
            FinalizerSource second = FinalizerSource.Create();
            FinalizerSource third = FinalizerSource.Create();
            ulong firstId = first.Id();
            ulong secondId = second.Id();
            ulong thirdId = third.Id();

            using Barrier start = new Barrier(2);
            Task<FinalizerMultiDependent?> build = Task.Run(
                () =>
                {
                    start.SignalAndWait();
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
                () =>
                {
                    start.SignalAndWait();
                    Thread.SpinWait(20_000);
                    Thread.Yield();
                    second.Dispose();
                }
            );

            FinalizerMultiDependent? dependent = build.GetAwaiter().GetResult();
            disposeSecond.GetAwaiter().GetResult();
            first.Dispose();
            third.Dispose();

            if (dependent is null)
            {
                second.Dispose();
                first = null!;
                second = null!;
                third = null!;
                WaitFor(
                    () =>
                        FinalizerSource.SourceDropsFor(firstId) >= 1
                        && FinalizerSource.SourceDropsFor(secondId) >= 1
                        && FinalizerSource.SourceDropsFor(thirdId) >= 1,
                    maxSteps: 300
                );
                Assert.Equal(0ul, FinalizerSource.DependentDropsFor(secondId));
                Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(secondId));
                continue;
            }

            successful++;
            Assert.True(dependent.Ping());
            for (int pressure = 0; pressure < 8; pressure++)
            {
                GcPressureStep();
            }
            Assert.Equal(0ul, FinalizerSource.SourceDropsFor(secondId));

            dependent.Dispose();
            dependent = null!;
            second.Dispose();
            first = null!;
            second = null!;
            third = null!;

            WaitFor(
                () =>
                    FinalizerSource.SourceDropsFor(firstId) >= 1
                    && FinalizerSource.SourceDropsFor(secondId) >= 1
                    && FinalizerSource.SourceDropsFor(thirdId) >= 1
                    && FinalizerSource.DependentDropsFor(secondId) >= 1,
                maxSteps: 300
            );
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(firstId));
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(secondId));
            Assert.Equal(0ul, FinalizerSource.BadOrderDropsFor(thirdId));
        }

        Assert.True(successful > 0);
    }

    [Fact]
    public void Concurrent_NativeCallVsSelfDispose_IsSafe()
    {
        for (int i = 0; i < 30; i++)
        {
            GcRaceProbe probe = GcRaceProbe.Create();
            using ManualResetEventSlim started = new ManualResetEventSlim(false);
            Task<ulong> call = Task.Run(
                () =>
                {
                    started.Set();
                    return probe.DropsDuringSpin(45);
                }
            );

            Assert.True(started.Wait(TimeSpan.FromSeconds(2)));
            Thread.Sleep(5);
            probe.Dispose();

            try
            {
                ulong drops = call.GetAwaiter().GetResult();
                Assert.Equal(0ul, drops);
            }
            catch (ObjectDisposedException)
            {
            }

            probe.Dispose();
        }
    }

    private static OpaqueSliceView CreatePinnedViewAndDropBuffer(
        out WeakReference weakBuffer,
        out ulong expectedSum
    )
    {
        byte[] bytes = new byte[1024];
        ulong sum = 0;
        for (int i = 0; i < bytes.Length; i++)
        {
            bytes[i] = (byte)(i % 251);
            sum += bytes[i];
        }

        weakBuffer = new WeakReference(bytes);
        expectedSum = sum;
        return OpaqueSliceView.Parse(bytes);
    }

    [Fact]
    public void PinnedDependency_KeepsManagedBackingAliveUntilDependentIsDisposed()
    {
        DrainFinalizers();

        OpaqueSliceView view = CreatePinnedViewAndDropBuffer(out WeakReference weakBuffer, out ulong sum);

        for (int i = 0; i < 20; i++)
        {
            GcPressureStep();
        }

        Assert.True(weakBuffer.IsAlive);
        Assert.Equal(sum, view.Sum());

        view.Dispose();
        view = null!;

        WaitFor(() => !weakBuffer.IsAlive, maxSteps: 200);
    }

    [Fact]
    public unsafe void NullPointerPin_ReleasesItsMemoryHandleExactlyOnce()
    {
        using NullPointerMemoryManager memory = new NullPointerMemoryManager();
        DiplomatPinnedMemory pin = DiplomatPinnedMemory.Pin<byte>(memory.Memory);

        pin.Dispose();
        pin.Dispose();

        Assert.Equal(1, memory.UnpinCalls);
    }

    [Fact]
    public unsafe void TransferredPinDependency_ReleasesWhenDependentStateCloses()
    {
        using NullPointerMemoryManager memory = new NullPointerMemoryManager();
        DiplomatPinnedMemory pin = DiplomatPinnedMemory.Pin<byte>(memory.Memory);
        using RustDependencyTransaction transaction = RustDependencyTransaction.Acquire(pin);
        RustHandle<int> dependent = RustHandle<int>.Borrowed((int*)1, transaction.Transfer());

        pin.Dispose();
        Assert.Equal(0, memory.UnpinCalls);

        dependent.Dispose();
        Assert.Equal(1, memory.UnpinCalls);
    }

    [Fact]
    public void ActivePressure_BorrowedSpan_SourceDoesNotDropInAccessWindow()
    {
        DrainFinalizers();
        MyString.ResetDropProbe();

        DiplomatBorrowedSpan<byte> span = BorrowSpanAndDisposeOwner();
        string decoded = "";

        using (CancellationTokenSource cts = new CancellationTokenSource())
        {
            Task pressure = Task.Run(
                () =>
                {
                    while (!cts.IsCancellationRequested)
                    {
                        GcPressureStep();
                        Thread.Yield();
                    }
                }
            );

            for (int i = 0; i < 50; i++)
            {
                span.WithSpan(v => decoded = Utf8String(v));
                Assert.Equal(0ul, MyString.DropCount());
            }

            cts.Cancel();
            Assert.True(pressure.Wait(TimeSpan.FromSeconds(5)));
        }

        Assert.Equal("borrowed span source", decoded);
        span = default;

        WaitFor(() => MyString.DropCount() >= 1, 300);
        Assert.Equal(1ul, MyString.DropCount());
    }

    [Fact]
    public void ActivePressure_BorrowedOpaque_SourceDoesNotDropInAccessWindow()
    {
        DrainFinalizers();
        OpaqueThinVec.ResetDropProbe();

        OpaqueThin view = BorrowOpaqueAndDisposeOwner();

        RunWithGcPressure(
            () =>
            {
                for (int i = 0; i < 50; i++)
                {
                    _ = view.A;
                    _ = view.C;
                    Assert.Equal(0ul, OpaqueThinVec.DropCount());
                }
            }
        );

        view.Dispose();
        view = null!;

        WaitFor(() => OpaqueThinVec.DropCount() == 1);
        Assert.Equal(1ul, OpaqueThinVec.DropCount());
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
    public void DependencyTransaction_TransferReusesParamsArray_AndCompactsNulls()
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

    [Fact]
    public unsafe void BorrowedNullPointer_WithDependencies_ReleasesOnDispose()
    {
        RefCountProbeHandle dependency = new RefCountProbeHandle();
        using RustDependencyTransaction tx = RustDependencyTransaction.Acquire(dependency);

        RustHandle<int> borrowed = RustHandle<int>.Borrowed((int*)0, tx.Transfer());
        Assert.True(borrowed.IsNull);

        borrowed.Dispose();
        dependency.Dispose();
        Assert.Equal(1, dependency.ReleaseHandleCalls);
    }

}
