Add-Type -AssemblyName System.Drawing
$blocks = [Collections.Generic.List[byte[]]]::new()
$sizes = 16,24,32,48,64,128,256
foreach ($size in $sizes) {
    $img = [Drawing.Bitmap]::new($size,$size)
    $g = [Drawing.Graphics]::FromImage($img)
    $g.SmoothingMode = 'AntiAlias'
    $g.ScaleTransform($size/100, $size/100)
    function Polygon($p,$a,$b){
        $br = [Drawing.Drawing2D.LinearGradientBrush]::new([Drawing.Rectangle]::new(0,0,100,100),[Drawing.ColorTranslator]::FromHtml($a),[Drawing.ColorTranslator]::FromHtml($b),65.0)
        $pts = for ($i=0;$i -lt $p.Length;$i+=2){[Drawing.PointF]::new($p[$i],$p[$i+1])}
        $g.FillPolygon($br,[Drawing.PointF[]]$pts)
        $br.Dispose()
    }
    Polygon @(10,40,43,7,93,7,60,40) '#BBFFE4' '#66FFBD'
    Polygon @(10,40,60,40,10,90) '#5DF3AE' '#10BB81'
    Polygon @(33,90,70,53,93,53,57,90) '#63FFBF' '#9AFCD1'
    $ms = [IO.MemoryStream]::new()
    $img.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
    $blocks.Add($ms.ToArray())
    $img.Dispose(); $ms.Dispose(); $g.Dispose()
}
[IO.File]::WriteAllBytes("$PSScriptRoot/assets/emerald.png",$blocks[-1])
$s = [IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot/assets/emerald.ico"))
$s.Write([uint16]0); $s.Write([uint16]1); $s.Write([uint16]$sizes.Count)
$offset = 6+16*$sizes.Count
for ($i=0; $i -lt $sizes.Count; $i++){
    $s.Write([byte]($sizes[$i]%256)); $s.Write([byte]($sizes[$i]%256))
    $s.Write([uint16]0); $s.Write([uint16]1); $s.Write([uint16]32)
    $s.Write([int]$blocks[$i].Length); $s.Write([int]$offset)
    $offset+=$blocks[$i].Length
}
foreach ($buf in $blocks){$s.Write([byte[]]$buf)}
$s.Close()

