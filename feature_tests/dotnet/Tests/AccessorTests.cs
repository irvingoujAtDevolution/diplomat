using System;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class AccessorTests
{
    [Fact]
    public void InstanceGetter_ReadsValue()
    {
        using RenamedVectorTest vector = new RenamedVectorTest();

        Assert.Equal((nuint)0, vector.Len);

        vector.Push(1.5);

        Assert.Equal((nuint)1, vector.Len);
    }

    [Fact]
    public void NamedGetter_UsesAttrName()
    {
        using AttrOpaque1Renamed value = new AttrOpaque1Renamed();

        Assert.Equal((byte)123, value.Abirenamed);
    }

    [Fact]
    public void MergedGetterSetter_RoundTrips()
    {
        using MyString value = new MyString("old");

        value.Str = "merged 餐";

        Assert.Equal("merged 餐", value.Str);
    }

    [Fact]
    public void StructGetter_ReadsValue()
    {
        RenamedStructWithAttrs value = RenamedStructWithAttrs.NewFallible(true, 32);

        Assert.Equal(5u, value.C);
    }

    [Fact]
    public void InstanceGetter_OnDisposedInstance_Throws()
    {
        MyString value = new MyString("x");
        value.Dispose();

        Assert.Throws<ObjectDisposedException>(() => value.Str);
        Assert.Throws<ObjectDisposedException>(() => value.Str = "y");
    }
}
