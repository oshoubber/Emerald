# Desktop composition test for the Emerald instance started by this script.
$ErrorActionPreference='Stop'
New-Item -ItemType Directory -Force "$PSScriptRoot/results" | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class WindowTest {
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,[Out]int[] r);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int t,int flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int state);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,int m,IntPtr w,IntPtr l);
}
'@
[void][WindowTest]::SetThreadDpiAwarenessContext(-4)
$app = Start-Process (Resolve-Path "$PSScriptRoot/../dist/Emerald.exe") -WorkingDirectory $env:TEMP -PassThru
$back=[Windows.Forms.Form]::new()
$back.FormBorderStyle='None'
$back.ShowInTaskbar=$false
$back.BackColor=[Drawing.Color]::FromArgb(230,200,140)
function Check($label){
    $r=[int[]]::new(4)
    [void][WindowTest]::GetWindowRect($h,$r)
    $w=$r[2]-$r[0]; $height=$r[3]-$r[1]
    if($w -lt 900 -or $height -lt 638){throw 'Window not ready'}
    $back.Bounds=[Drawing.Rectangle]::new($r[0]-4,$r[1]-4,$w+8,$height+8)
    $back.TopMost=$true
    $back.Show()
    [void][WindowTest]::SetWindowPos($h,-1,0,0,0,0,0x43)
    [void][WindowTest]::SetWindowPos($back.Handle,$h,$r[0]-4,$r[1]-4,$w+8,$height+8,0x50)
    $back.Refresh()
    [Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 350
    $im=[Drawing.Bitmap]::new(96,96)
    $g=[Drawing.Graphics]::FromImage($im)
    $report=@()
    foreach($j in 0,1){
        foreach($i in 0,1){
            $x=$r[0]+($w-48)*$i
            $y=$r[1]+($height-48)*$j
            $g.CopyFromScreen($x,$y,48*$i,48*$j,[Drawing.Size]::new(48,48))
            $pt=$im.GetPixel(3+89*$i,3+89*$j)
            $hit=[WindowTest]::SendMessageW($h,0x84,0,((($y+12+23*$j) -shl 16) -bor (($x+12+23*$i) -band 65535)))
            $report+="RGB=$($pt.R),$($pt.G),$($pt.B) hit=$hit"
        }
    }
    $g.Dispose()
    $im.Save("$PSScriptRoot/results/$label.png",[Drawing.Imaging.ImageFormat]::Png)
    $im.Dispose()
    "$label ${w}x${height} DPI=$([WindowTest]::GetDpiForWindow($h)) $report"
}
try{
    for($i=0;$i -lt 100 -and $app.MainWindowTitle -ne 'Emerald';$i++){Start-Sleep -Milliseconds 100;$app.Refresh()}
    Start-Sleep 1
    $app.Refresh()
    $h=$app.MainWindowHandle
    if(!$h){throw 'No test window'}
    Start-Sleep 1
    Check 'startup'
    $scale=[WindowTest]::GetDpiForWindow($h)/96
    [void][WindowTest]::SetWindowPos($h,0,0,0,960*$scale,660*$scale,0x16)
    Check 'resized'
    [void][WindowTest]::ShowWindow($h,3)
    Start-Sleep -Milliseconds 400
    "Maximized=$([WindowTest]::IsZoomed($h))"
    [void][WindowTest]::ShowWindow($h,9)
    Start-Sleep -Milliseconds 400
    Check 'restored'
}finally{
    $back.Dispose()
    if(!$app.HasExited){[void]$app.CloseMainWindow();[void]$app.WaitForExit(4000)}
}
