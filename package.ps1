#Requires -Version 7.0
param([switch]$ApplyWaveDefaults,[switch]$SaveWaveProfile,[switch]$StartInTray,[switch]$StageOnly)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $target = Join-Path $PSScriptRoot 'target'
    if (Test-Path -LiteralPath $target) {
        if (((Get-Item -LiteralPath $target).Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            !(Test-Path -LiteralPath (Join-Path $target 'CACHEDIR.TAG'))) {
            throw 'Expected a local Cargo target directory.'
        }
    }
    ./notices.ps1
    cargo test --locked --offline --release --target-dir target --quiet
    if ($LASTEXITCODE) { throw 'Emerald tests failed.' }
    cargo build --locked --offline --release --target-dir target
    if ($LASTEXITCODE) { throw 'Emerald build failed.' }
    if ($StageOnly) {
        New-Item -ItemType Directory -Path target/staged -Force | Out-Null
        Copy-Item -LiteralPath target/release/Emerald.exe -Destination target/staged/Emerald.exe -Force
        Get-FileHash target/staged/Emerald.exe
        return
    }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    $exe = Join-Path $PSScriptRoot 'dist/Emerald.exe'
    $stage = Join-Path $target 'Emerald.update'
    $hash = (Get-FileHash -LiteralPath 'target/release/Emerald.exe').Hash
    Copy-Item -LiteralPath 'target/release/Emerald.exe' -Destination $stage -Force
    if ((Get-FileHash -LiteralPath $stage).Hash -ne $hash) { throw 'Invalid staged executable.' }
    $update = Test-Path -LiteralPath $exe
    if ($update) {
        # X hides the window. Send the standard application-update notification
        # to this installation's tray host only, never to other Windows apps.
        if (-not ('EmeraldPackage' -as [type])) {
            Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class EmeraldPackage {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")]
    static extern bool PostMessageW(IntPtr window, uint msg, IntPtr a, IntPtr b);
    public static bool Close(uint expected) {
        var host = FindWindow("Emerald.Tray.71b57cb9-22c2-4710-88ec-54ee6139501e", null);
        return host != IntPtr.Zero && GetWindowThreadProcessId(host, out uint owner) != 0
            && owner == expected && PostMessageW(host, 0x16, new IntPtr(1), new IntPtr(1));
    }
    public static void FlushHiddenClose(uint expected) {
        // Older builds need a paint to process the pending quit when hidden.
        var w = FindWindow("Window Class", "Emerald");
        if (w != IntPtr.Zero && GetWindowThreadProcessId(w, out uint owner) != 0 && owner == expected)
            PostMessageW(w, 0x0f, IntPtr.Zero, IntPtr.Zero);
    }
}
'@
        }
        $running = @(Get-Process -Name Emerald -ErrorAction SilentlyContinue | Where-Object Path -eq $exe)
        if ($running.Count -gt 1) { throw 'Multiple Emerald instances. Update deferred.' }
        foreach ($proc in $running) {
            if ($proc.HasExited) { continue }
            if (-not [EmeraldPackage]::Close($proc.Id)) { throw 'Emerald update deferred.' }
            if (-not $proc.WaitForExit(1500)) { [EmeraldPackage]::FlushHiddenClose($proc.Id) }
            if (-not $proc.WaitForExit(13500)) {
                throw 'Emerald did not exit normally. Update deferred.'
            }
        }
        try {
            [IO.File]::Replace($stage, $exe, (Join-Path $target 'Emerald.previous'))
        } catch {
            if ($running.Count -gt 0 -and (Test-Path -LiteralPath $exe)) {
                Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe)
            }
            throw
        }
    } else {
        Move-Item -LiteralPath $stage -Destination $exe
    }
    $package = Get-FileHash -LiteralPath 'dist/Emerald.exe'
    if ($package.Hash -ne (Get-FileHash -LiteralPath 'target/release/Emerald.exe').Hash) {
        throw 'Portable executable mismatch.'
    }
    $package
    if ($update) {
        $launch = @{}
        if ($ApplyWaveDefaults) { $launch.ArgumentList = '--apply-wave-defaults' }
        if ($ApplyWaveDefaults -and $SaveWaveProfile) { $launch.ArgumentList = '--apply-wave-defaults --save-wave-profile' }
        if ($StartInTray) { $launch.ArgumentList = ("$($launch.ArgumentList) --start-in-tray").Trim() }
        $app = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru @launch
        if (-not $app.WaitForInputIdle(10000) -or $app.WaitForExit(900)) {
            throw 'Update installed, but Emerald startup was not confirmed.'
        }
        Write-Host "Restarted Emerald (PID $($app.Id))."
    }
    # Keep the signed-off copy in dist as the only searchable app executable.
    if ((Resolve-Path -LiteralPath $target).Path -ne $target -or
        (Get-ChildItem -LiteralPath $target -Recurse -Force -Attributes ReparsePoint | Select-Object -First 1)) {
        throw 'Refusing to clean a redirected cache.'
    }
    cargo clean --target-dir $target --offline
    if ($LASTEXITCODE) { throw 'Unable to clean the Cargo cache.' }
} finally {
    Pop-Location
}
