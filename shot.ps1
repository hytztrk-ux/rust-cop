param([string]$out = "shot.png", [int]$wait = 6, [switch]$keep, [string]$screen = "")
# -screen settings -> RUSTCOP_SCREEN=settings (yalnız debug derlemede ayarlar ekranı doğrudan açılır)
if ($screen) { $env:RUSTCOP_SCREEN = $screen } else { Remove-Item Env:\RUSTCOP_SCREEN -ErrorAction SilentlyContinue }
New-Item -ItemType Directory -Force -Path (Split-Path -Parent (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) $out)) | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W {
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
 public struct RECT { public int L, T, R, B; } }
"@
$d = Split-Path -Parent $MyInvocation.MyCommand.Path
$p = Get-Process rust_cop -ErrorAction SilentlyContinue | Select -First 1
if (-not $keep -or -not $p) {
  Get-Process rust_cop -ErrorAction SilentlyContinue | Stop-Process -Force
  $env:RUSTCOP_MUTE = '1'  # testler ve ekran goruntuleri her zaman sessiz
$p = Start-Process -FilePath "$d\target\debug\rust_cop.exe" -WorkingDirectory $d -PassThru
}
Start-Sleep -Seconds $wait
$p.Refresh(); $h = $p.MainWindowHandle
$r = New-Object W+RECT; [W]::GetClientRect($h, [ref]$r) | Out-Null
$bmp = New-Object System.Drawing.Bitmap ([Math]::Max(1,$r.R)), ([Math]::Max(1,$r.B))
$g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
[W]::PrintWindow($h, $hdc, 3) | Out-Null   # 1 = client only, 2 = full content (GPU)
$g.ReleaseHdc($hdc); $bmp.Save("$d\$out"); "saved $out $($r.R)x$($r.B)"
