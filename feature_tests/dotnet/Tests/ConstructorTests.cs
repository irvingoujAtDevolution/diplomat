using System;
using System.Runtime.CompilerServices;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

// A constructor chains to the from-raw-handle ctor via a private static
// helper that hands back the raw pointer only — never a temporary managed
// wrapper. These tests exercise that mechanism directly (round-tripped
// state, overload resolution, and no leftover-wrapper double-free), on top
// of the call-site migrations covered in the type-specific test files.
public class ConstructorTests
{
    [Fact]
    public void Constructor_RoundTripsState()
    {
        using MyString value = new MyString("ctor 餐");

        Assert.Equal("ctor 餐", value.Str);
    }

    [Fact]
    public void OverloadedConstructors_PickByArity()
    {
        using AttrOpaque1Renamed zeroArg = new AttrOpaque1Renamed();
        using AttrOpaque1Renamed oneArg = new AttrOpaque1Renamed(5);

        Assert.Equal((byte)77, zeroArg.method_renamed);
        Assert.Equal((byte)77, oneArg.method_renamed);
    }

    [Fact]
    public void NamedConstructor_RendersUnderResolvedName()
    {
        using MyString value = MyString.Unsafe("named 𐐷");

        Assert.Equal("named 𐐷", value.Str);
    }

    // No temporary wrapper exists between the raw call and the constructor
    // taking ownership, so a GC pass right after construction must not
    // double-free the handle a leftover wrapper's finalizer would have freed.
    [MethodImpl(MethodImplOptions.NoInlining | MethodImplOptions.AggressiveOptimization)]
    private static MyString ConstructThenForceGc()
    {
        MyString value = new MyString("gc-safe");
        GC.Collect();
        GC.WaitForPendingFinalizers();
        return value;
    }

    [Fact]
    public void Constructor_SurvivesGcRightAfterConstruction()
    {
        using MyString value = ConstructThenForceGc();

        Assert.Equal("gc-safe", value.Str);
    }

    [Fact]
    public void Constructor_DisposeIsIdempotent()
    {
        MyString value = new MyString("dispose-me");

        value.Dispose();
        value.Dispose(); // second Dispose is a no-op, must not double-free
    }

    [Fact]
    public void StructConstructor_AssignsAllFields()
    {
        MyStruct s = new MyStruct(123);

        Assert.Equal((byte)17, s.A);
        Assert.True(s.B);
        Assert.Equal((byte)209, s.C);
        Assert.Equal(1234ul, s.D);
        Assert.Equal(123, s.E);
        Assert.Equal(MyEnum.B, s.G);
    }
}
