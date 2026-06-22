using System;
using System.Runtime.CompilerServices;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

// TDD red tests for the .NET backend's borrow-soundness gap.
//
// `BorrowParent.View()` returns a `BorrowChild` whose Rust type is
// `Box<BorrowChild<'a>>` — it holds a `&BorrowParent` and is only valid while
// the parent lives. The generated C# `BorrowChild` wrapper stores only a raw
// pointer and keeps NO managed reference to the parent, so nothing ties the
// two lifetimes together on the managed side.
//
// HYPOTHESIS: a live child does not keep its parent alive, so the GC can
// collect (and finalize -> Destroy) the parent while the child is still in
// use, leaving the child pointing at freed Rust memory (use-after-free).
//
// These tests assert the DESIRED (sound) behaviour, so they FAIL on the
// current backend and should PASS once keep-alive edges are added.
public class BorrowSoundnessTests
{
    // Sanity: while everything is alive the borrow works and reads the
    // parent's value back. This passes today and must keep passing.
    [Fact]
    public void View_WhileParentAlive_GetReturnsParentValue()
    {
        using BorrowParent parent = BorrowParent.Create(42);
        Assert.Equal(42u, parent.Value());

        using BorrowChild child = parent.View();
        Assert.Equal(42u, child.Get());

        GC.KeepAlive(parent);
    }

    // Create a parent, take a child borrowing it, then drop the only strong
    // reference to the parent. Returns a weak reference to the parent plus the
    // still-live child. `NoInlining` ensures the parent local cannot stay
    // rooted in the caller's frame.
    [MethodImpl(MethodImplOptions.NoInlining)]
    private static (WeakReference parentRef, BorrowChild child) MakeChildAndDropParent()
    {
        BorrowParent parent = BorrowParent.Create(42);
        BorrowChild child = parent.View();
        return (new WeakReference(parent), child);
        // `parent` local goes out of scope here; only the (weak) reference and
        // the child remain. A sound backend would have `child` hold a strong
        // reference to `parent`.
    }

    // Core proof: the child must keep its parent alive. Today it does not, so
    // after a full GC the parent is collected while the child is still live.
    [Fact]
    public void Child_KeepsParent_AliveAcrossGc()
    {
        (WeakReference parentRef, BorrowChild child) = MakeChildAndDropParent();

        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect();

        Assert.True(
            parentRef.IsAlive,
            "live BorrowChild must keep its borrowed-from BorrowParent alive; " +
            "it was collected (and finalized -> Destroyed) while the child is still in use = use-after-free");

        GC.KeepAlive(child);
    }
}
