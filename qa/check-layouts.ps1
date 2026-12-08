#Requires -Version 7.0
# Build with cargo build --release --features visual-fixtures first.
# Captures only Emerald's own frames. No cursor movement or key injection.
param([string[]]$Only, [string]$Exe = "$PSScriptRoot/../target/release/Emerald.exe")
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$out = New-Item -ItemType Directory -Force "$PSScriptRoot/results/layouts"
$pages = [ordered]@{
    Desk = '--studio'
    Picker = '--studio --studio-picker'
    Focus = '--studio --studio-focus'
    Profiles = '--profiles'
    Save = '--mouse-fixture --device=00ab --save-device-profile'
    Setup = '--profiles --edit-setup'
    Settings = '--settings'
    Mouse = '--mouse-fixture --device=00ab'
    Warning = '--mouse-fixture --device=00ab --warning-preview'
    Receipt = '--mouse-fixture --device=00ab --confirmed-preview'
    Buttons = '--mouse-fixture --device=00ab --customize'
    Keys = '--device=0228 --customize'
    Painter = '--device=0228 --key-painter'
    Wave = '--device=0228 --lighting --preview-wave=0228'
}
Add-Type -AssemblyName System.Drawing
foreach ($size in 'compact','regular') {
    foreach ($page in $pages.GetEnumerator()) {
        if ($Only -and $page.Key -notin $Only) { continue }
        $name = "$size-$($page.Key)"
        $file = Join-Path $out.FullName "$name.png"
        $start = [Diagnostics.ProcessStartInfo]::new($Exe)
        $start.UseShellExecute = $false
        $start.Arguments = $page.Value + $(if ($size -eq 'compact') { ' --compact' })
        $start.Environment['EMERALD_SNAPSHOT'] = $file
        $start.Environment['EMERALD_CAPTURE_EXIT'] = '1'
        $p = [Diagnostics.Process]::Start($start)
        if (!$p.WaitForExit(25000) -or $p.ExitCode -ne 0) { throw "Capture failed: $name" }
        $img = [Drawing.Bitmap]::FromFile($file)
        $thumb = [Drawing.Bitmap]::new($img,560,[int](560*$img.Height/$img.Width))
        $thumb.Save("$($out.FullName)/$name-small.png",[Drawing.Imaging.ImageFormat]::Png)
        $thumb.Dispose()
        $img.Dispose()
        $p.Dispose()
        Write-Output $file
    }
}
