#Requires -Version 7.0
# Build with cargo build --release --features visual-fixtures first.
# Captures only Emerald's own frames. No cursor movement or key injection.
param([string[]]$Only, [string]$Exe = "$PSScriptRoot/../target/release/Emerald.exe")
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$out = New-Item -ItemType Directory -Force "$PSScriptRoot/results/layouts"
$pages = [ordered]@{
    GalleryKeys = '--product-fixture --sheet=0'
    GalleryMice = '--product-fixture --sheet=1'
    GalleryAudio = '--product-fixture --sheet=2'
    GalleryDesk = '--product-fixture --sheet=3'
    GalleryHardware = '--product-fixture --sheet=4'
    GalleryControllers = '--product-fixture --sheet=5'
    Wolverine = '--product-fixture --device=0a4c --preview-phase=1'
    WolverineDemo = '--demo-wolverine'
    WolverineMenu = '--demo-wolverine --customize --controller-menu'
    WolverineM4 = '--demo-wolverine --customize --controller-menu=4'
    WolverineM5 = '--demo-wolverine --customize --controller-menu=5'
    WolverineM6 = '--demo-wolverine --customize --controller-menu=6'
    WolverineScrolled = '--demo-wolverine --customize --controller-menu=5 --controller-scroll'
    WolverineM1 = '--demo-wolverine --customize --controller-menu=1'
    WolverineM2 = '--demo-wolverine --customize --controller-menu=2'
    WolverineKeyList = '--demo-wolverine --customize --controller-edited --controller-menu=3'
    WolverineTriggers = '--demo-wolverine --controller-triggers'
    WolverineChanges = '--demo-wolverine --customize --controller-edited'
    WolverineShare = '--product-fixture --device=0a7c --customize --controller-menu=7'
    WolverineCustomize = '--product-fixture --device=0a4c --customize --preview-phase=1'
    WolverineLighting = '--product-fixture --device=0a4c --lighting --preview-phase=1'
    Wolverine2D = '--product-fixture --device=0a4c --customize --flat-preview'
    WolverineEdge = '--product-fixture --device=0a4c --controller-edge'
    WolverineSide = '--product-fixture --device=0a4c --controller-side'
    WolverineButtons = '--product-fixture --device=0a4c --controller-buttons'
    WolverineBack = '--product-fixture --device=0a3f --preview-phase=1 --controller-back --controller-slot=19'
    WolverineFlat = '--product-fixture --device=0a2e --flat-preview --controller-slot=2'
    WolverineV2 = '--product-fixture --device=0a29 --controller-back'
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
    Profiles = '--setup-status --profile-list'
    Macros = '--macro-fixture'
    MacroEditor = '--macro-fixture --editor'
    MacroRecording = '--macro-fixture --editor --recording-preview'
    MacroNew = '--macro-fixture --new-macro'
    ProfileOpen = '--setup-status --profile-list --expanded'
    ProfileChanged = '--setup-status --profile-list --changed'
    Save = '--mouse-fixture --device=00ab --save-device-profile'
    Setup = '--profiles --edit-setup'
    SetupPending = '--profiles --setup-status'
    SetupComplete = '--profiles --setup-status --complete'
    SetupWarning = '--profiles --setup-status --unconfirmed'
    Settings = '--settings'
    UpdateAvailable = '--settings --update-preview=available'
    UpdateProgress = '--settings --update-preview=progress'
    UpdateError = '--settings --update-preview=error'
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
    Kraken = '--product-fixture --device=0504'
    Kitty = '--product-fixture --device=0560'
    BlackShark = '--product-fixture --device=ffff --sample-name=Razer_BlackShark_V2'
    Barracuda = '--product-fixture --device=ffff --sample-name=Razer_Barracuda_X'
    MiniMic = '--product-fixture --device=ffff --sample-name=Razer_Seiren_V3_Mini'
    SeirenX = '--product-fixture --device=ffff --sample-name=Razer_Seiren_X'
    Nommo = '--product-fixture --device=0517'
    Leviathan = '--product-fixture --device=ffff --sample-name=Razer_Leviathan_V2'
    Buds = '--product-fixture --device=ffff --sample-name=Razer_Hammerhead'
    BW4 = '--product-fixture --device=028d'
    BW4Standard = '--product-fixture --device=0287'
    Ornata = '--product-fixture --device=021e'
    Abyssus = '--product-fixture --device=0020'
    Tkl = '--product-fixture --device=0243'
    BW75 = '--product-fixture --device=02a5'
    Mini65 = '--product-fixture --device=0258'
    Mini60 = '--product-fixture --device=0257'
    Tartarus = '--product-fixture --device=0244'
    Viper = '--product-fixture --device=00c0'
    DeathAdder = '--product-fixture --device=00b6'
    Naga = '--product-fixture --device=00a7'
    Vertical = '--product-fixture --device=00c7'
    ProClickMini = '--product-fixture --device=009a'
    Orochi = '--product-fixture --device=0094'
    Laptop = '--product-fixture --device=026a'
    Monitor = '--product-fixture --device=0f12'
    Cradle = '--product-fixture --device=007e'
    StandV2 = '--product-fixture --device=0f20'
    Bungee = '--product-fixture --device=0f1d'
    Hub = '--product-fixture --device=0f21'
    Tower = '--product-fixture --device=0f17'
    LaptopStand = '--product-fixture --device=0f0d'
    Pad = '--product-fixture --device=0f26'
    Module = '--product-fixture --device=00b3'
    FlatKraken = '--product-fixture --device=0504 --flat-preview'
    FlatBW4 = '--product-fixture --device=028d --flat-preview'
    FlatViper = '--product-fixture --device=00c0 --flat-preview'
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
    WolverineV4 = '--product-fixture --device=0a7c --customize --preview-phase=1'
    WolverineMode = '--product-fixture --device=0a7a --preview-phase=1'
    WolverineSticks = '--product-fixture --device=0a7d --controller-sticks'
    WolverineCalibration = '--product-fixture --device=0a7d --controller-calibrate'
    WolverinePC = '--product-fixture --device=0a7d'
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
