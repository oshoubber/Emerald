#Requires -Version 7.0
# Build with cargo build --release --features visual-fixtures first.
# Captures only Emerald's own frames. No cursor movement or key injection.
param([string[]]$Only, [string]$Exe = "$PSScriptRoot/../target/release/Emerald.exe")
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$out = New-Item -ItemType Directory -Force "$PSScriptRoot/results/layouts"
$pages = [ordered]@{
    Desk = '--studio'
    DeskStopped = '--studio --studio-stopped'
    Assignments = '--studio --studio-assignments'
    Picker = '--studio --studio-picker'
    Focus = '--studio --studio-focus'
    FocusStopped = '--studio --studio-focus --studio-stopped'
    StudioDefault = '--studio --studio-default'
    FocusAdd = '--studio --studio-focus --layer-new'
    FocusMouse = '--studio --studio-focus --studio-device=1'
    FocusZones = '--studio --studio-focus --studio-device=1 --studio-zones'
    FocusMat = '--studio --studio-focus --studio-device=3'
    FocusSeven = '--studio --studio-focus --studio-seven'
    Layers = '--studio --studio-layers'
    Seven = '--studio --studio-seven'
    SevenEnd = '--studio --studio-seven --layer-end'
    Expanded = '--studio --studio-seven --layer-expand'
    Blend = '--studio --studio-seven --layer-blend'
    WaveLayer = '--studio --studio-seven --layer-wave'
    NewLayer = '--studio --studio-seven --layer-new'
    FocusLayers = '--studio --studio-focus --studio-layers'
    Profiles = '--profiles'
    Save = '--mouse-fixture --device=00ab --save-device-profile'
    Setup = '--profiles --edit-setup'
    SetupPending = '--profiles --setup-status'
    SetupComplete = '--profiles --setup-status --complete'
    SetupWarning = '--profiles --setup-status --unconfirmed'
    Settings = '--settings'
    Mouse = '--mouse-fixture --device=00ab'
    Flat = '--mouse-fixture --device=00ab --flat-preview'
    FlatButtons = '--mouse-fixture --device=00ab --flat-preview --customize'
    Warning = '--mouse-fixture --device=00ab --warning-preview'
    Receipt = '--mouse-fixture --device=00ab --confirmed-preview'
    Buttons = '--mouse-fixture --device=00ab --customize'
    Side = '--mouse-fixture --device=00ab --customize --side-view'
    Underside = '--mouse-fixture --device=00ab --customize --bottom-view'
    ButtonList = '--mouse-fixture --device=00ab --customize --button-list'
    KeyboardPhoto = '--product-fixture --device=0228'
    DockPhoto = '--product-fixture --device=00a4'
    BasePhoto = '--product-fixture --device=0f08'
    MicPhoto = '--product-fixture --device=056f'
    FireflyPhoto = '--product-fixture --device=0c04'
    ExtendedPhoto = '--product-fixture --device=0c02'
    MatPending = '--product-fixture --device=0c02 --lighting --apply-preview=pending'
    MatApplied = '--product-fixture --device=0c02 --lighting --apply-preview=confirmed'
    MatSettled = '--product-fixture --device=0c02 --lighting --apply-preview=expired'
    KeyboardSettled = '--product-fixture --device=0228 --lighting --apply-preview=expired'
    FlatKeyboard = '--product-fixture --device=0228 --flat-preview'
    FlatDock = '--product-fixture --device=00a4 --flat-preview'
    FlatBase = '--product-fixture --device=0f08 --flat-preview'
    FlatMic = '--product-fixture --device=056f --flat-preview'
    FlatFirefly = '--product-fixture --device=0c04 --flat-preview'
    FlatExtended = '--product-fixture --device=0c02 --flat-preview'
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
        # Exercise both renderer teardown and lazy initialization in a live context.
        if ($page.Key -in 'Flat','Mouse') {
            $start.Arguments += ' --switch-preview'
            $start.Environment['EMERALD_CAPTURE_LATER'] = Join-Path $out.FullName "$name-switched.png"
        }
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
