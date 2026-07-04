using System;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class MyStringTests
{
    [Fact]
    public void Constructor_Str_RoundTripsUtf8()
    {
        using MyString value = new MyString("hello 餐");

        Assert.Equal("hello 餐", value.Str);
    }

    [Fact]
    public void Unsafe_Str_RoundTripsUtf8()
    {
        using MyString value = MyString.Unsafe("unsafe 𐐷");

        Assert.Equal("unsafe 𐐷", value.Str);
    }

    [Fact]
    public void StrSetter_ReplacesValue()
    {
        using MyString value = new MyString("old");

        value.Str = "new 餐";

        Assert.Equal("new 餐", value.Str);
    }

    [Fact]
    public void StringInputs_RejectNull()
    {
        // Cast needed: within this same-assembly test project, `null!` is
        // otherwise ambiguous between this public `string` constructor and
        // the internal from-raw-handle one (both accept a null literal).
        Assert.Throws<ArgumentNullException>(() => new MyString((string)null!));

        using MyString value = new MyString("value");
        Assert.Throws<ArgumentNullException>(() => value.Str = null!);
    }
}
