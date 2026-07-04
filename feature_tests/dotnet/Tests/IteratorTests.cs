using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class IteratorTests
{
    [Fact]
    public void Foreach_CollectsAllElements()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 1, 2, 3 });

        var collected = new List<byte>();
        foreach (byte value in iterable)
        {
            collected.Add(value);
        }

        Assert.Equal(new byte[] { 1, 2, 3 }, collected);
    }

    [Fact]
    public void Foreach_OverEmptyIterable_YieldsNothing()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(Array.Empty<byte>());

        foreach (byte value in iterable)
        {
            Assert.Fail($"unexpected element {value} from an empty iterable");
        }
    }

    [Fact]
    public void ManualEnumeration_MoveNextCurrentSequence()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 10, 20 });
        using IEnumerator<byte> enumerator = iterable.GetEnumerator();

        Assert.True(enumerator.MoveNext());
        Assert.Equal(10, enumerator.Current);
        Assert.True(enumerator.MoveNext());
        Assert.Equal(20, enumerator.Current);
        Assert.False(enumerator.MoveNext());
        // MoveNext after exhaustion stays false rather than throwing or wrapping.
        Assert.False(enumerator.MoveNext());
    }

    [Fact]
    public void Current_BeforeFirstMoveNext_Throws()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 1 });
        using IEnumerator<byte> enumerator = iterable.GetEnumerator();

        Assert.Throws<InvalidOperationException>(() => enumerator.Current);
    }

    [Fact]
    public void Current_AfterExhaustion_Throws()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 1 });
        using IEnumerator<byte> enumerator = iterable.GetEnumerator();

        Assert.True(enumerator.MoveNext());
        Assert.False(enumerator.MoveNext());

        Assert.Throws<InvalidOperationException>(() => enumerator.Current);
    }

    [Fact]
    public void NonGenericEnumerator_BoxesCurrent_AndResetIsUnsupported()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 5 });
        System.Collections.IEnumerable nonGeneric = iterable;
        System.Collections.IEnumerator enumerator = nonGeneric.GetEnumerator();

        Assert.True(enumerator.MoveNext());
        Assert.Equal((byte)5, enumerator.Current);
        Assert.Throws<NotSupportedException>(() => enumerator.Reset());

        (enumerator as IDisposable)?.Dispose();
    }

    [Fact]
    public void Linq_WorksThroughIEnumerable()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 1, 2, 3 });

        List<int> doubled = iterable.Select(value => value * 2).ToList();

        Assert.Equal(new[] { 2, 4, 6 }, doubled);
    }

    [Fact]
    public void Foreach_OverOwnedOpaqueElements_YieldsLiveHandles()
    {
        using RenamedOpaqueIterable iterable = new RenamedOpaqueIterable(3);

        int count = 0;
        foreach (AttrOpaque1Renamed item in iterable)
        {
            using AttrOpaque1Renamed element = item;
            Assert.Equal(77, element.method_renamed);
            count++;
        }

        Assert.Equal(3, count);
    }

    [Fact]
    public void Foreach_OverBorrowedOpaqueElements_YieldsLiveViews()
    {
        using RenamedOpaqueRefIterable iterable = new RenamedOpaqueRefIterable(2);

        int count = 0;
        foreach (AttrOpaque1Renamed item in iterable)
        {
            Assert.Equal(77, item.method_renamed);
            count++;
        }

        Assert.Equal(2, count);
    }

    [Fact]
    public void GetEnumerator_OnDisposedIterable_Throws()
    {
        RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 1 });
        iterable.Dispose();

        Assert.Throws<ObjectDisposedException>(() => iterable.GetEnumerator());
    }

    [Fact]
    public void MoveNext_OnDisposedEnumerator_Throws()
    {
        using RenamedMyIterable iterable = new RenamedMyIterable(new byte[] { 1 });
        IEnumerator<byte> enumerator = iterable.GetEnumerator();
        enumerator.Dispose();

        Assert.Throws<ObjectDisposedException>(() => enumerator.MoveNext());
    }

    // The iterator borrows the iterable (`iter<'a>(&'a self)`), so the
    // enumerator's edges are the only thing rooting the iterable once the
    // caller drops it — exactly what a `foreach` over a temporary does.
    // AggressiveOptimization forces the JIT liveness that drops the owner at
    // its last use, so a missing edge would surface as a UAF here.
    [MethodImpl(MethodImplOptions.NoInlining | MethodImplOptions.AggressiveOptimization)]
    private static IEnumerator<byte> EnumeratorFromDroppedIterable()
    {
        return new RenamedMyIterable(new byte[] { 9, 8, 7 }).GetEnumerator();
    }

    [Fact]
    public void Enumerator_KeepsIterableAliveAcrossGc()
    {
        IEnumerator<byte> enumerator = EnumeratorFromDroppedIterable();

        for (int i = 0; i < 10; i++)
        {
            _ = new byte[256 * 1024];
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }

        var collected = new List<byte>();
        while (enumerator.MoveNext())
        {
            collected.Add(enumerator.Current);
        }

        Assert.Equal(new byte[] { 9, 8, 7 }, collected);
        enumerator.Dispose();
    }

    [Fact]
    public void LinqFirst_OverBorrowedElements_SurvivesEnumeratorAutoDispose()
    {
        using RenamedOpaqueRefIterable iterable = new RenamedOpaqueRefIterable(2);

        // LINQ's First() disposes the enumerator before the element is used.
        // The borrowed-element enumerator defers its native free to the
        // finalizer, so the escaped element stays valid.
        AttrOpaque1Renamed first = iterable.First();

        Assert.Equal(77, first.method_renamed);
    }

    // foreach's `finally` disposes the enumerator the moment we escape the
    // loop, and nothing else references the Vec afterwards. The escaped
    // element (a non-owning view into the Vec's storage) only stays valid
    // because the enumerator's Dispose defers the native free and keeps its
    // edges — element -> enumerator -> Vec stays a GC-reachable chain.
    [MethodImpl(MethodImplOptions.NoInlining | MethodImplOptions.AggressiveOptimization)]
    private static OpaqueThin EscapeFirstElementFromForeach()
    {
        foreach (OpaqueThin element in OpaqueThinVec.CreateSingle(42, 2.5f, "rooted"))
        {
            return element;
        }
        throw new InvalidOperationException("expected one element");
    }

    [Fact]
    public void EscapedBorrowedElement_SurvivesEnumeratorAutoDisposeAcrossGc()
    {
        OpaqueThin element = EscapeFirstElementFromForeach();

        for (int i = 0; i < 10; i++)
        {
            _ = new byte[256 * 1024];
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }

        // Reads the owner's heap-backed String through the borrow — a UAF if
        // the enumerator's auto-Dispose had freed the iterator or its edges.
        Assert.Equal(42, element.A);
        Assert.Equal("rooted", element.C);
        GC.KeepAlive(element);
    }

    [Fact]
    public void BorrowedElementEnumerator_DisposedThenMoveNextOrCurrent_Throws()
    {
        using RenamedOpaqueRefIterable iterable = new RenamedOpaqueRefIterable(1);
        IEnumerator<AttrOpaque1Renamed> enumerator = iterable.GetEnumerator();
        enumerator.Dispose();

        Assert.Throws<ObjectDisposedException>(() => enumerator.MoveNext());
        Assert.Throws<ObjectDisposedException>(() => enumerator.Current);
    }

    [MethodImpl(MethodImplOptions.NoInlining | MethodImplOptions.AggressiveOptimization)]
    private static int EnumerateAndDropEverything()
    {
        int count = 0;
        foreach (OpaqueThin element in OpaqueThinVec.CreateSingle(7, 1.5f, "transient"))
        {
            count++;
        }
        return count;
    }

    // Iterable, enumerator, and elements all dead together — the deferred
    // finalizer must run cleanly: release the native iterator, then free the
    // strong GCHandle rooting the edges. WaitForPendingFinalizers turns a
    // throwing finalizer (double-free, Free on an unallocated handle) into a
    // hard failure of the test run. Finalizer ORDER itself is not
    // deterministically observable from C#, so correctness of the ordering is
    // pinned by the generated-shape unit test instead.
    [Fact]
    public void DeferredEnumerator_FinalizesCleanlyAfterAllReferencesDropped()
    {
        int count = EnumerateAndDropEverything();
        Assert.Equal(1, count);

        for (int i = 0; i < 10; i++)
        {
            _ = new byte[256 * 1024];
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }
    }
}
