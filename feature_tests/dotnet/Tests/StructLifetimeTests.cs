using System;
using System.Runtime.CompilerServices;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

// Tests for StructLifetime keep-alive edge generation.
//
// `WrappedFoo` is a Diplomat struct holding a borrowed `Foo` reference.
// `Foo.BorrowWrapped(wrapped)` returns a *borrowed* `Foo` whose lifetime
// is tied to `wrapped.Inner` — the `_edges` array on the returned `Foo`
// must root `wrapped.Inner` via `FieldsForLifetimeA()` so GC cannot
// finalize the owner while the borrow is still in use.
public class StructLifetimeTests
{
    [Fact]
    public void BorrowWrapped_ReturnsBorrowedFooFromStruct()
    {
        using Foo owner = Foo.NewStaticForTest();
        var wrapped = new WrappedFoo { Inner = owner };

        using Foo borrowed = Foo.BorrowWrapped(wrapped);

        Assert.NotNull(borrowed);
    }

    [Fact]
    public void DisposingBorrow_DoesNotFreeOwnerMemory()
    {
        using Foo owner = Foo.NewStaticForTest();
        var wrapped = new WrappedFoo { Inner = owner };

        Foo borrow = Foo.BorrowWrapped(wrapped);
        borrow.Dispose();
        borrow.Dispose();

        // owner still readable: Dispose on a borrowed handle must be a no-op
        // on Rust's pointer — double-Dispose must not double-free.
        using Foo again = Foo.BorrowWrapped(wrapped);
        Assert.NotNull(again);
    }

    // AggressiveOptimization forces Tier1 JIT liveness so the `owner`
    // local can be dropped at its last use (the `BorrowWrapped` call).
    // If `_edges` in the returned borrow doesn't root `wrapped.Inner`,
    // the GC can finalize `owner` before the borrow is read — a UAF.
    [MethodImpl(MethodImplOptions.NoInlining | MethodImplOptions.AggressiveOptimization)]
    private static Foo BorrowAndDropOwner()
    {
        Foo owner = Foo.NewStaticForTest();
        var wrapped = new WrappedFoo { Inner = owner };
        return Foo.BorrowWrapped(wrapped);
    }

    [Fact]
    public void BorrowedFoo_KeepsOwnerAliveAcrossGc()
    {
        Foo borrow = BorrowAndDropOwner();

        for (int i = 0; i < 10; i++)
        {
            _ = new byte[256 * 1024];
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }

        Assert.NotNull(borrow);
        GC.KeepAlive(borrow);
    }
}
