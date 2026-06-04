using System;
using System.Diagnostics;
using System.Runtime;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// GC mode (workstation vs server) is a process-start setting, not switchable in-process. When the
/// caller requests a mode that differs from the running process's resolved mode, this relaunches the
/// same exe with the SAME argv under the right <c>DOTNET_gcServer</c> env var, so the child resolves
/// to the requested mode. A guard env var prevents infinite relaunch loops.
/// </summary>
public static class GcLauncher
{
    private const string GuardEnv = "IRONVNC_GC_RELAUNCHED";

    /// <summary>
    /// If <paramref name="requestedMode"/> ("workstation"|"server") is given and the current process
    /// does not already match it (and we have not already relaunched), spawn a child with the right
    /// GC env var, forward its stdout/stderr to ours, wait, and return the child's exit code. Returns
    /// null when no relaunch is needed (caller should continue running in-process).
    /// </summary>
    public static int? MaybeRelaunch(string? requestedMode, string[] args)
    {
        if (requestedMode == null)
        {
            return null;
        }

        var wantServer = requestedMode switch
        {
            "workstation" => false,
            "server" => true,
            _ => throw new ArgumentException($"Invalid --gc value: {requestedMode} (expected workstation|server)"),
        };

        // Already in the requested mode, or already relaunched once: run in-process.
        if (GCSettings.IsServerGC == wantServer || Environment.GetEnvironmentVariable(GuardEnv) == "1")
        {
            return null;
        }

        var exePath = Environment.ProcessPath
            ?? throw new InvalidOperationException("Cannot determine the current executable path for GC relaunch.");

        var psi = new ProcessStartInfo(exePath)
        {
            UseShellExecute = false,
            RedirectStandardOutput = false, // inherit parent's stdout/stderr directly
            RedirectStandardError = false,
        };

        foreach (var a in args)
        {
            psi.ArgumentList.Add(a);
        }

        psi.Environment["DOTNET_gcServer"] = wantServer ? "1" : "0";
        psi.Environment[GuardEnv] = "1";

        Console.WriteLine($"[gc] relaunching under DOTNET_gcServer={(wantServer ? "1" : "0")} to honor --gc {requestedMode}");

        using var child = Process.Start(psi)
            ?? throw new InvalidOperationException("Failed to start GC relaunch child process.");
        child.WaitForExit();
        return child.ExitCode;
    }
}
