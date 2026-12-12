#Requires -Version 7.0
# Snapshot build only. Capture 6 seconds of normal idle redraws with simulated inputs.
param([string]$Label = 'view', [string]$Exe = "$PSScriptRoot/../target/release/Emerald.exe", [switch]$Gpu)
$ErrorActionPreference='Stop'
$out = New-Item -ItemType Directory -Force "$PSScriptRoot/results/layouts"
$screens = if ($Gpu) { 'Overview','Flat','Background','Customize' } else { 'Customize','Overview' }
foreach ($screen in $screens) {
    $file = Join-Path $out.FullName "$Label-$screen.png"
    $start = [Diagnostics.ProcessStartInfo]::new((Resolve-Path $Exe).Path)
    $start.UseShellExecute = $false
    $start.Arguments = '--mouse-fixture --device=00ab --visual-benchmark'
    if ($screen -eq 'Customize') { $start.Arguments += ' --customize' }
    if ($screen -eq 'Flat') { $start.Arguments += ' --flat-preview' }
    # Isolate preferences. Mode 1 simulates focus without forcing repaints during the 8s sample.
    $start.Environment['LOCALAPPDATA'] = Join-Path $out.FullName 'view-fixture'
    $start.Environment['EMERALD_MOTION_TEST'] = if ($screen -eq 'Background') { '0' } else { '1' }
    $start.Environment['EMERALD_OFFSCREEN']='1'
    $start.Environment['EMERALD_SNAPSHOT']=$file
    $start.Environment['EMERALD_CAPTURE_EXIT']='1'
    $p = [Diagnostics.Process]::Start($start)
    try {
        Start-Sleep -Milliseconds 1800
        $p.Refresh()
        $t = $p.TotalProcessorTime.TotalMilliseconds
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $usage = ''
        if ($Gpu) {
            $samples = Get-Counter "\GPU Engine(pid_$($p.Id)_*engtype_3d)\Utilization Percentage" -SampleInterval 1 -MaxSamples 5
            $values = $samples.CounterSamples | Where-Object Status -eq 0
            if (!$values) { throw "No 3D counter samples for $screen" }
            $usage = '  {0:0.000}% GPU' -f ($values | Measure-Object -Property CookedValue -Average).Average
        } else {
            Start-Sleep -Milliseconds 5000
        }
        $p.Refresh()
        $cpu = 100*($p.TotalProcessorTime.TotalMilliseconds-$t)/$timer.Elapsed.TotalMilliseconds/[Environment]::ProcessorCount
        $ws = $p.WorkingSet64/1MB
        if (!$p.WaitForExit(15000) -or $p.ExitCode) { throw 'Capture failed' }
        $fps=Get-Content -LiteralPath ([IO.Path]::ChangeExtension($file,'fps'))
        "$Label $screen   {0:0.00}% CPU$usage  {1:0.0} MiB working set   $fps fps" -f $cpu,$ws
    } finally { $p.Dispose() }
}
