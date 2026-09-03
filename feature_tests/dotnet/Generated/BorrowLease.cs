using System;
using System.Threading;

namespace Somelib.Diplomat;

#nullable enable

internal enum BorrowKind
{
    Shared,
    Exclusive,
}

internal interface IBorrowLease : ILifetimeEdge
{
    void MoveToEdge();
    ILifetimeEdge IntoVersionedEdge();
}

internal interface IVersionedReference : ILifetimeEdge
{
    /// A dependency hold is always a live shared lease on the source.
    IBorrowLease Lease();
}

internal sealed unsafe class BorrowLease<T> : IBorrowLease, IDisposable where T : unmanaged
{
    private RustHandle<T>? _owner;
    private readonly BorrowKind _kind;
    private IBorrowLease[] _dependencies;
    private bool _ownedByEdge;

    internal BorrowLease(
        RustHandle<T> owner,
        BorrowKind kind,
        T* ptr,
        IBorrowLease[] dependencies)
    {
        _owner = owner;
        _kind = kind;
        _dependencies = dependencies;
        Ptr = ptr;
    }

    internal T* Ptr { get; }

    public void MoveToEdge()
    {
        _ownedByEdge = true;
    }

    public ILifetimeEdge IntoVersionedEdge()
    {
        RustHandle<T> owner = TakeOwner();
        MutationVersion mutationVersion = owner.ExitBorrowKeepingReference(_kind);
        try
        {
            ReleaseDependencies(TakeDependencies());
            return new VersionedReference(owner, mutationVersion);
        }
        catch
        {
            owner.ReleaseNativeReference();
            throw;
        }
    }

    public void Dispose()
    {
        if (!_ownedByEdge)
        {
            Release();
        }
    }

    public void Release()
    {
        RustHandle<T>? owner = Interlocked.Exchange(ref _owner, null);
        if (owner is null)
        {
            return;
        }

        try
        {
            ReleaseDependencies(TakeDependencies());
        }
        finally
        {
            owner.ReleaseBorrow(_kind);
        }
    }

    private RustHandle<T> TakeOwner()
    {
        RustHandle<T>? owner = Interlocked.Exchange(ref _owner, null);
        if (owner is null)
        {
            throw new ObjectDisposedException(nameof(BorrowLease<T>));
        }

        return owner;
    }

    private IBorrowLease[] TakeDependencies() => Interlocked.Exchange(
        ref _dependencies,
        System.Array.Empty<IBorrowLease>());

    private static void ReleaseDependencies(IBorrowLease[] dependencies)
    {
        for (int i = dependencies.Length - 1; i >= 0; i--)
        {
            dependencies[i].Release();
        }
    }

    /// A reference to the source plus the version the view saw. It holds no borrow;
    /// each call re-borrows through <see cref="IVersionedReference.Lease"/>.
    private sealed class VersionedReference : IVersionedReference
    {
        private RustHandle<T>? _owner;
        private readonly MutationVersion _expectedMutationVersion;

        internal VersionedReference(RustHandle<T> owner, MutationVersion mutationVersion)
        {
            _owner = owner;
            _expectedMutationVersion = mutationVersion;
        }

        IBorrowLease IVersionedReference.Lease()
        {
            RustHandle<T>? owner = Volatile.Read(ref _owner);
            if (owner is null)
            {
                throw new ObjectDisposedException(nameof(VersionedReference));
            }

            return owner.TryLeaseCurrentVersion(_expectedMutationVersion)
                ?? throw new InvalidOperationException(
                    "This borrowed view was invalidated by mutation of its source."
                );
        }

        public void Release()
        {
            RustHandle<T>? owner = Interlocked.Exchange(ref _owner, null);
            owner?.ReleaseNativeReference();
        }
    }
}