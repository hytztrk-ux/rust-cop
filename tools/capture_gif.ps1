# Muted bot run of the release build; grabs 640px-wide JPEG frames of two time windows (PrintWindow) into target\gif_frames.
# File name: s<seg>_<n>_<ms since window appeared>.jpg. Close the game when done.
param([double[]]$Starts = @(2.2, 53.6), [double]$Len = 5.0, [int]$Fps = 14, [double]$Offset = 0.0)
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$out = Join-Path $root 'target\gif_frames'
Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $out | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W2 {
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
 public struct RECT { public int L, T, R, B; } }
"@
Get-Process rust_cop -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-Item test_log.txt -ErrorAction SilentlyContinue
$env:RUSTCOP_BOT = '1'; $env:RUSTCOP_MUTE = '1'
$p = Start-Process .\target\release\rust_cop.exe -WorkingDirectory $root -PassThru
$p.Refresh()
while (-not $p.HasExited -and $p.MainWindowHandle -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 20; $p.Refresh() }
$sw = [Diagnostics.Stopwatch]::StartNew()
$h = $p.MainWindowHandle
$jpg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | ? { $_.MimeType -eq 'image/jpeg' }
$ep = New-Object Drawing.Imaging.EncoderParameters 1
$ep.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 88L
$step = 1000.0 / $Fps
for ($s = 0; $s -lt $Starts.Count; $s++) {
  $t0 = ($Starts[$s] + $Offset) * 1000; $t1 = $t0 + $Len * 1000; $n = 0
  while ($sw.ElapsedMilliseconds -lt $t0 -and -not $p.HasExited) { Start-Sleep -Milliseconds 5 }
  while ($sw.ElapsedMilliseconds -lt $t1 -and -not $p.HasExited) {
    $t = $sw.ElapsedMilliseconds
    $p.Refresh(); $h = $p.MainWindowHandle
    $r = New-Object W2+RECT; [W2]::GetClientRect($h, [ref]$r) | Out-Null
    if ($n -eq 0 -and $r.R -le 0) { "dbg t=$t h=$h exited=$($p.HasExited) R=$($r.R)" }
    if ($r.R -gt 0) {
      $bmp = New-Object Drawing.Bitmap $r.R, $r.B
      $g = [Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
      [W2]::PrintWindow($h, $hdc, 3) | Out-Null
      $g.ReleaseHdc($hdc); $g.Dispose()
      $nh = [int]([Math]::Round(640.0 * $r.B / $r.R))
      $sm = New-Object Drawing.Bitmap 640, $nh
      $g2 = [Drawing.Graphics]::FromImage($sm); $g2.InterpolationMode = 'HighQualityBicubic'
      $g2.DrawImage($bmp, 0, 0, 640, $nh); $g2.Dispose(); $bmp.Dispose()
      $sm.Save((Join-Path $out ("s{0}_{1:000}_{2}.jpg" -f ($s+1), $n, $t)), $jpg, $ep); $sm.Dispose()
      $n++
    }
    $wait = $step - ($sw.ElapsedMilliseconds - $t)
    if ($wait -gt 1) { Start-Sleep -Milliseconds ([int]$wait) }
  }
}
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Get-Process rust_cop -ErrorAction SilentlyContinue | Stop-Process -Force
"done: $((Get-ChildItem $out).Count) frames"
