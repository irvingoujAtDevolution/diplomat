using System;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class AccessorTests
{
    [Fact]
    public void InstanceGetter_ReadsValue()
    {
        using RenamedVectorTest vector = RenamedVectorTest.New();

        Assert.Equal((nuint)0, vector.Len);

        vector.Push(1.5);

        Assert.Equal((nuint)1, vector.Len);
    }

    [Fact]
    public void NamedGetter_UsesAttrName()
    {
        using AttrOpaque1Renamed value = AttrOpaque1Renamed.totally_not_New();

        Assert.Equal((byte)123, value.Abirenamed);
    }

    [Fact]
    public void MergedGetterSetter_RoundTrips()
    {
        using MyString value = MyString.New("old");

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
        MyString value = MyString.New("x");
        value.Dispose();

        Assert.Throws<ObjectDisposedException>(() => value.Str);
        Assert.Throws<ObjectDisposedException>(() => value.Str = "y");
    }
}
