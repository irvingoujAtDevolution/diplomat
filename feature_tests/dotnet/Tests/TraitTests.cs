using System;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using Somelib;
using Somelib.Diplomat;
using Xunit;

namespace Somelib.FeatureTests;

public class TraitTests
{
    private sealed class SimpleFallibleTester : FallibleTesterTrait
    {
        public int VoidCalls;
        public Func<uint, uint>? OnResult;
        public Action? OnVoid;

        public void TestVoidTraitFn()
        {
            VoidCalls++;
            OnVoid?.Invoke();
        }

        public uint TestResultOutput(uint x)
        {
            return OnResult != null ? OnResult(x) : x + 10;
        }
    }

    private sealed class AsyncVoidImplicitImpl : FallibleTesterTrait
    {
        public async void TestVoidTraitFn()
        {
            await Task.Yield();
        }

        public uint TestResultOutput(uint x) => x;
    }

    private sealed class AsyncVoidExplicitImpl : FallibleTesterTrait
    {
        async void FallibleTesterTrait.TestVoidTraitFn()
        {
            await Task.Yield();
        }

        uint FallibleTesterTrait.TestResultOutput(uint x) => x;
    }

    private sealed class StoredAsyncVoidImpl : StoredSendSyncTrait
    {
        public async void Notify()
        {
            await Task.Yield();
        }

        public int Compute(int x) => x;
    }

    private sealed class CountingStoredImpl : StoredSendSyncTrait
    {
        public int NotifyCount;
        public int ComputeCount;

        public void Notify() => Interlocked.Increment(ref NotifyCount);

        public int Compute(int x)
        {
            Interlocked.Increment(ref ComputeCount);
            return x * 2;
        }
    }

    private sealed class RichImpl : RichDotnetTrait
    {
        public Func<byte[], ushort[], uint[], string, byte[], string, bool>? OnSlicesFn;
        public Func<FFIError, TraitEnumStruct, TraitEnumStruct>? OnEnumAndStructFn;
        public Func<FFIError>? OnEnumReturnFn;
        public Action<string, TraitBuffer, TraitBuffer?>? OnOwnedFn;
        public Action<TraitBuffer, TraitBuffer, TraitBuffer?>? OnBorrowedFn;

        public bool OnSlices(byte[] u8s, ushort[] u16s, uint[] u32s, string utf8, byte[] rawUtf8, string utf16)
            => OnSlicesFn?.Invoke(u8s, u16s, u32s, utf8, rawUtf8, utf16) ?? false;

        public TraitEnumStruct OnEnumAndStruct(FFIError e, TraitEnumStruct s)
            => OnEnumAndStructFn?.Invoke(e, s) ?? s;

        public FFIError OnEnumReturn()
            => OnEnumReturnFn?.Invoke() ?? FFIError.User;

        public void OnOwnedOpaques(string tag, TraitBuffer first, TraitBuffer? second)
            => OnOwnedFn?.Invoke(tag, first, second);

        public void OnBorrowedOpaques(TraitBuffer shared, TraitBuffer exclusive, TraitBuffer? opt)
            => OnBorrowedFn?.Invoke(shared, exclusive, opt);
    }

    [Fact]
    public void FallibleTesterTrait_BasicDispatchAndErrors()
    {
        var impl = new SimpleFallibleTester();
        FallibleTraitWrapper.TestWithTrait(impl);
        Assert.Equal(1, impl.VoidCalls);

        Assert.Equal(17u, FallibleTraitWrapper.TestResultOutput(impl, 7));

        // Expected business error propagates exact enum variant.
        impl.OnResult = _ => throw new FFIErrorException(FFIError.User);
        FFIErrorException userEx = Assert.Throws<FFIErrorException>(() =>
            FallibleTraitWrapper.TestResultOutput(impl, 1));
        Assert.Equal(FFIError.User, userEx.Inner);

        // Unexpected managed exception maps to FFIError.Ffi without crashing.
        impl.OnResult = _ => throw new InvalidOperationException("boom");
        FFIErrorException ffiEx = Assert.Throws<FFIErrorException>(() =>
            FallibleTraitWrapper.TestResultOutput(impl, 1));
        Assert.Equal(FFIError.Ffi, ffiEx.Inner);

        // Rust method ignoring trait Result still returns cleanly even if trait throws.
        impl.OnVoid = () => throw new ArgumentException("ignored by Rust");
        FallibleTraitWrapper.TestWithTrait(impl);
        Assert.Equal(2, impl.VoidCalls);
    }

    [Fact]
    public void NullTrait_ThrowsArgumentNullException()
    {
        Assert.Throws<ArgumentNullException>(() => FallibleTraitWrapper.TestWithTrait(null!));
        Assert.Throws<ArgumentNullException>(() => FallibleTraitWrapper.TestResultOutput(null!, 1));
    }

    [Fact]
    public void AsyncVoidTraitImplementation_IsRejectedBeforeEnteringRust()
    {
        Assert.Throws<ArgumentException>(() =>
            FallibleTraitWrapper.TestWithTrait(new AsyncVoidImplicitImpl()));
        Assert.Throws<ArgumentException>(() =>
            FallibleTraitWrapper.TestWithTrait(new AsyncVoidExplicitImpl()));
    }

    [Fact]
    public void InvalidEnumDiscriminants_AreSanitizedToFfiError()
    {
        // Invalid enum thrown inside FFIErrorException.
        var errImpl = new SimpleFallibleTester
        {
            OnResult = _ => throw new FFIErrorException((FFIError)123),
        };
        FFIErrorException thrown = Assert.Throws<FFIErrorException>(() =>
            FallibleTraitWrapper.TestResultOutput(errImpl, 1));
        Assert.Equal(FFIError.Ffi, thrown.Inner);

        // Invalid enum returned in Ok(FFIError).
        var okEnumImpl = new RichImpl
        {
            OnEnumReturnFn = () => (FFIError)999,
        };
        FFIErrorException okEnumEx = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunEnumReturn(okEnumImpl));
        Assert.Equal(FFIError.Ffi, okEnumEx.Inner);

        // Invalid enum returned inside Ok(TraitEnumStruct).
        var okStructImpl = new RichImpl
        {
            OnEnumAndStructFn = (_, _) => new TraitEnumStruct { Flag = true, Err = (FFIError)(-42) },
        };
        FFIErrorException okStructEx = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunEnumAndStruct(okStructImpl, true));
        Assert.Equal(FFIError.Ffi, okStructEx.Inner);
    }

    [Fact]
    public void Trait_CopiesAllSliceAndStringTypes_IncludingEmpty_AndReturnsBool()
    {
        var impl = new RichImpl
        {
            OnSlicesFn = (u8s, u16s, u32s, utf8, rawUtf8, utf16) =>
            {
                if (u8s.Length == 0)
                {
                    Assert.Empty(u16s);
                    Assert.Empty(u32s);
                    Assert.Equal(string.Empty, utf8);
                    Assert.Empty(rawUtf8);
                    Assert.Equal(string.Empty, utf16);
                    return false;
                }

                Assert.Equal(new byte[] { 1, 2, 255 }, u8s);
                Assert.Equal(new ushort[] { 10, 65535 }, u16s);
                Assert.Equal(new uint[] { 100, 0xDEAD_BEEFu }, u32s);
                Assert.Equal("hello", utf8);
                Assert.Equal(new byte[] { 0xFF, 0x00, (byte)'r', (byte)'a', (byte)'w' }, rawUtf8);
                Assert.Equal("hi😀", utf16);
                return true;
            },
        };

        Assert.True(DotnetTraitRunner.RunSlices(impl, false));
        Assert.False(DotnetTraitRunner.RunSlices(impl, true));
    }

    [Fact]
    public void Trait_RoundTripsValidEnumAndStruct()
    {
        var impl = new RichImpl
        {
            OnEnumReturnFn = () => FFIError.User,
            OnEnumAndStructFn = (e, s) =>
            {
                Assert.Equal(FFIError.User, e);
                Assert.True(s.Flag);
                Assert.Equal(FFIError.User, s.Err);
                return new TraitEnumStruct { Flag = false, Err = FFIError.Ffi };
            },
        };

        Assert.Equal(FFIError.User, DotnetTraitRunner.RunEnumReturn(impl));
        TraitEnumStruct result = DotnetTraitRunner.RunEnumAndStruct(impl, true);
        Assert.False(result.Flag);
        Assert.Equal(FFIError.Ffi, result.Err);
    }

    [Fact]
    public void Trait_ReceivesOwnedAndOptionalOwnedOpaques()
    {
        TraitBuffer? keptFirst = null;
        TraitBuffer? keptSecond = null;
        var impl = new RichImpl
        {
            OnOwnedFn = (tag, first, second) =>
            {
                Assert.Equal("tag", tag);
                keptFirst = first;
                keptSecond = second;
            },
        };

        DotnetTraitRunner.RunOwnedOpaques(impl, true);
        using (keptFirst)
        using (keptSecond)
        {
            Assert.NotNull(keptFirst);
            Assert.NotNull(keptSecond);
            Assert.Equal("owned-1", keptFirst!.Get());
            Assert.Equal("owned-2", keptSecond!.Get());
            keptFirst.Set("mutated");
            Assert.Equal("mutated", keptFirst.Get());
        }

        keptFirst = null;
        keptSecond = null;
        DotnetTraitRunner.RunOwnedOpaques(impl, false);
        using (keptFirst)
        {
            Assert.NotNull(keptFirst);
            Assert.Null(keptSecond);
            Assert.Equal("owned-1", keptFirst!.Get());
        }
    }

    [Fact]
    public void Trait_BorrowedOpaques_EnforceMutabilityInvalidationAndThreadAffinity()
    {
        using TraitBuffer shared = TraitBuffer.New("ro");
        using TraitBuffer exclusive = TraitBuffer.New("rw");
        TraitBuffer? escapedShared = null;
        TraitBuffer? escapedExclusive = null;
        TraitBuffer? escapedOpt = null;

        var impl = new RichImpl
        {
            OnBorrowedFn = (s, e, opt) =>
            {
                escapedShared = s;
                escapedExclusive = e;
                escapedOpt = opt;
                Assert.Equal("ro", s.Get());
                Assert.NotNull(opt);
                Assert.Equal("ro", opt!.Get());
                e.Set("updated");
            },
        };

        DotnetTraitRunner.RunBorrowedOpaques(impl, shared, exclusive, true);
        Assert.Equal("updated", exclusive.Get());
        Assert.Throws<ObjectDisposedException>(() => _ = escapedShared!.Get());
        Assert.Throws<ObjectDisposedException>(() => _ = escapedExclusive!.Get());
        Assert.Throws<ObjectDisposedException>(() => _ = escapedOpt!.Get());

        // Null optional borrowed opaque works cleanly through try/finally.
        impl.OnBorrowedFn = (s, e, opt) =>
        {
            Assert.Null(opt);
            Assert.Equal("ro", s.Get());
            Assert.Equal("updated", e.Get());
        };
        DotnetTraitRunner.RunBorrowedOpaques(impl, shared, exclusive, false);

        // Mutating a shared borrow throws InvalidOperationException -> FFIError.Ffi.
        impl.OnBorrowedFn = (s, _, _) => s.Set("forbidden");
        FFIErrorException mutErr = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunBorrowedOpaques(impl, shared, exclusive, false));
        Assert.Equal(FFIError.Ffi, mutErr.Inner);
        Assert.Equal("ro", shared.Get());

        // Cross-thread use of borrowed opaque is rejected by NonSendGuard.
        Exception? bgError = null;
        impl.OnBorrowedFn = (_, e, _) =>
        {
            var thread = new Thread(() =>
            {
                try
                {
                    e.Set("other-thread");
                }
                catch (Exception ex)
                {
                    bgError = ex;
                }
            });
            thread.Start();
            thread.Join();
        };
        DotnetTraitRunner.RunBorrowedOpaques(impl, shared, exclusive, false);
        Assert.IsType<InvalidOperationException>(bgError);
        Assert.Equal("updated", exclusive.Get());

        // Escaped borrow is invalidated even if the trait method throws.
        TraitBuffer? escapedOnThrow = null;
        impl.OnBorrowedFn = (_, e, _) =>
        {
            escapedOnThrow = e;
            throw new InvalidOperationException("fail");
        };
        Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunBorrowedOpaques(impl, shared, exclusive, false));
        Assert.Throws<ObjectDisposedException>(() => _ = escapedOnThrow!.Get());
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CallTransientTrait()
    {
        var impl = new SimpleFallibleTester();
        FallibleTraitWrapper.TestWithTrait(impl);
        return new WeakReference(impl);
    }

    [Fact]
    public void TransientTrait_IsCollectedAfterCallReturns()
    {
        WeakReference weak = CallTransientTrait();
        TestGc.ForceUntil(() => !weak.IsAlive);
        Assert.False(weak.IsAlive);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static (StoredTraitHolder, WeakReference) CreateStoredHolder()
    {
        var impl = new CountingStoredImpl();
        StoredTraitHolder holder = StoredTraitHolder.New(impl);
        return (holder, new WeakReference(impl));
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference UseStoredHolderAndDrop()
    {
        (StoredTraitHolder holder, WeakReference weak) = CreateStoredHolder();
        TestGc.DrainFinalizers();
        Assert.True(weak.IsAlive);
        Assert.Equal(42, holder.CallCompute(21));

        // Exercise Send + Sync concurrent calls from native Rust std::thread::spawn threads.
        int total = holder.CallFromThreads(4, 25);
        int expected = 0;
        for (int t = 0; t < 4; t++)
        {
            for (int i = 0; i < 25; i++)
            {
                expected += (t * 100 + i) * 2;
            }
        }
        Assert.Equal(expected, total);
        return weak;
    }

    [Fact]
    public void StoredSendSyncTrait_LivesWithHolderAndRunsConcurrentlyFromRustThreads()
    {
        WeakReference weak = UseStoredHolderAndDrop();
        TestGc.ForceUntil(() => !weak.IsAlive);
        Assert.False(weak.IsAlive);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference FailSecondTraitCreation()
    {
        var first = new CountingStoredImpl();
        Assert.Throws<ArgumentException>(() =>
            DotnetTraitRunner.RunTwoTraits(first, new StoredAsyncVoidImpl(), 5));
        Assert.Equal(0, first.NotifyCount);
        return new WeakReference(first);
    }

    [Fact]
    public void MultipleTraits_RollbackFreesFirstHandle_AndBothRunWhenValid()
    {
        WeakReference first = FailSecondTraitCreation();
        TestGc.ForceUntil(() => !first.IsAlive);
        Assert.False(first.IsAlive);

        var a = new CountingStoredImpl();
        var b = new CountingStoredImpl();
        Assert.Equal(28, DotnetTraitRunner.RunTwoTraits(a, b, 7));
        Assert.Equal(1, a.NotifyCount);
        Assert.Equal(1, b.NotifyCount);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CreateThenFreeTraitStructDirectly()
    {
        var impl = new SimpleFallibleTester();
        Raw.DiplomatTraitStruct_FallibleTesterTrait raw = Trait_FallibleTesterTrait.Create(impl);
        Trait_FallibleTesterTrait.Free(ref raw);
        // Free must be idempotent once zeroed.
        Trait_FallibleTesterTrait.Free(ref raw);
        return new WeakReference(impl);
    }

    [Fact]
    public void TraitFreeHelper_ReleasesHandleExactlyOnce()
    {
        WeakReference weak = CreateThenFreeTraitStructDirectly();
        TestGc.ForceUntil(() => !weak.IsAlive);
        Assert.False(weak.IsAlive);
    }
}
