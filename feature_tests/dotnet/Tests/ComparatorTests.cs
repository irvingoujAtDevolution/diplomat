using System;
using System.Linq;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class ComparatorTests
{
    [Fact]
    public void CompareTo_OrdersByUnderlyingValue()
    {
        using RenamedComparable low = RenamedComparable.New(1);
        using RenamedComparable mid = RenamedComparable.New(5);
        using RenamedComparable high = RenamedComparable.New(9);

        Assert.True(low.CompareTo(mid) < 0);
        Assert.Equal(0, mid.CompareTo(mid));
        Assert.True(high.CompareTo(mid) > 0);
    }

    [Fact]
    public void CompareTo_Null_ReturnsPositive()
    {
        using RenamedComparable value = RenamedComparable.New(5);

        Assert.True(value.CompareTo(null) > 0);
    }

    [Fact]
    public void CompareTo_OnDisposedInstance_Throws()
    {
        RenamedComparable value = RenamedComparable.New(5);
        using RenamedComparable other = RenamedComparable.New(1);
        value.Dispose();

        Assert.Throws<ObjectDisposedException>(() => value.CompareTo(other));
    }

    [Fact]
    public void CompareTo_WithDisposedArgument_Throws()
    {
        using RenamedComparable value = RenamedComparable.New(5);
        RenamedComparable other = RenamedComparable.New(1);
        other.Dispose();

        Assert.Throws<ObjectDisposedException>(() => value.CompareTo(other));
    }

    [Fact]
    public void ArraySortAndOrderBy_UseIComparable()
    {
        using RenamedComparable one = RenamedComparable.New(1);
        using RenamedComparable five = RenamedComparable.New(5);
        using RenamedComparable nine = RenamedComparable.New(9);

        RenamedComparable[] sorted = { nine, one, five };
        Array.Sort(sorted);

        Assert.Same(one, sorted[0]);
        Assert.Same(five, sorted[1]);
        Assert.Same(nine, sorted[2]);

        RenamedComparable[] ordered = new[] { nine, one, five }.OrderBy(v => v).ToArray();

        Assert.Same(one, ordered[0]);
        Assert.Same(five, ordered[1]);
        Assert.Same(nine, ordered[2]);
    }
}
