# Read-only by default. -Cycle briefly shows Emerald, minimizes it, then hides it.
param([switch]$Cycle, [ValidateRange(2,60)][int]$Seconds=10,[switch]$StartupMotionTest,[switch]$PacingTest)
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class EmeraldCpu {
    // PROCESS_MEMORY_COUNTERS_EX2 on 64-bit Windows. Older systems may
    // supply only EX, so report an unavailable private working set as null.
    [DllImport("psapi")] static extern bool GetProcessMemoryInfo(IntPtr process, [In,Out] ulong[] counters, int size);
    public static double? PrivateWorkingMiB(IntPtr process) {
        var counters=new ulong[12];
        counters[0]=96;
        if(IntPtr.Size!=8 || !GetProcessMemoryInfo(process,counters,96) || counters[10]==0) return null;
        return Math.Round(counters[10]/1048576.0,1);
    }
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls,string name);
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32")] static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
    [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h,uint m,IntPtr w,IntPtr l,uint flags,uint ms,out UIntPtr result);
    public static IntPtr Window(uint pid,bool host) {
        IntPtr h=host? FindWindow("Emerald.Tray.71b57cb9-22c2-4710-88ec-54ee6139501e",null) : FindWindow("Window Class","Emerald");
        if(h==IntPtr.Zero || GetWindowThreadProcessId(h,out uint owner)==0 || owner!=pid) throw new Exception("Emerald window unavailable.");
        return h;
    }
    public static string State(uint pid) {
        var h=Window(pid,false);
        return !IsWindowVisible(h)?"tray":IsIconic(h)?"taskbar":GetForegroundWindow()==h?"focused":"unfocused";
    }
    public static long Frames(uint pid) {
        var ok=SendMessageTimeoutW(Window(pid,true),0x8004,IntPtr.Zero,IntPtr.Zero,2,1000,out UIntPtr frames);
        if(ok==IntPtr.Zero)throw new Exception("Emerald did not respond.");
        return (long)frames.ToUInt64();
    }
    public static void Change(uint pid,string state) {
        if(state=="focused")PostMessageW(Window(pid,true),0x8002,IntPtr.Zero,IntPtr.Zero);
        if(state=="taskbar")PostMessageW(Window(pid,false),0x112,new IntPtr(0xf020),IntPtr.Zero);
        if(state=="tray")PostMessageW(Window(pid,true),0x8003,IntPtr.Zero,IntPtr.Zero);
    }
}
'@
$exe=(Resolve-Path "$PSScriptRoot/../dist/Emerald.exe").Path
$p=Get-Process Emerald | Where-Object Path -eq $exe
if (@($p).Count -ne 1) { throw 'Expected one installed Emerald.' }
$states=if($PacingTest){'previous','new','tray'}elseif($StartupMotionTest){'animated','continuous','taskbar','tray'}elseif($Cycle){'focused','taskbar','tray'}else{'current'}
foreach($state in $states){
    $sampleLength=$Seconds
    if($state -in 'animated','continuous','previous','new'){
        $start=@{animated=10;continuous=26;previous=6;new=20}[$state]
        $sampleLength=@{animated=9;continuous=5;previous=9;new=15}[$state]
        $wait=$start-((Get-Date)-$p.StartTime).TotalSeconds
        if($wait -lt -2){throw 'Missed motion test window.'}
        if($wait -gt 0){Start-Sleep -Milliseconds ([int]($wait*1000))}
    }elseif($Cycle -or $StartupMotionTest -or $PacingTest){
        if($PacingTest){
            Start-Sleep 4
            Get-Content "$env:TEMP\Emerald-timing-$($p.Id).txt" -ErrorAction Continue
        }
        [EmeraldCpu]::Change($p.Id,$state); Start-Sleep 2
    }
    $seen=@{}
    $begin=[EmeraldCpu]::Frames($p.Id)
    $p.Refresh()
    $cpu=$p.CPU
    $sw=[Diagnostics.Stopwatch]::StartNew()
    do {
        $seen[[EmeraldCpu]::State($p.Id)]++
        Start-Sleep -Milliseconds 250
    } while ($sw.Elapsed.TotalSeconds -lt $sampleLength)
    $frames=[EmeraldCpu]::Frames($p.Id)-$begin
    $p.Refresh()
    $duration=$sw.Elapsed.TotalSeconds
    [pscustomobject]@{
        Mode=$state
        States=($seen|ConvertTo-Json -Compress)
        CPUPercent=[math]::Round(100*($p.CPU-$cpu)/$duration/[Environment]::ProcessorCount,3)
        UIDrawsPerSec=[math]::Round($frames/$duration,1)
        WorkingMiB=[math]::Round($p.WorkingSet64/1MB,1)
        PrivateWorkingMiB=[EmeraldCpu]::PrivateWorkingMiB($p.Handle)
        PrivateCommitMiB=[math]::Round($p.PrivateMemorySize64/1MB,1)
        PeakWorkingMiB=[math]::Round($p.PeakWorkingSet64/1MB,1)
    }|Format-List
}
