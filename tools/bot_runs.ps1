# N bot koşusu art arda (derleme bitmesini bekler). Sonuç: test_log_<tag><k>.txt, özet bot_runs_status.txt
param([int]$n = 4, [string]$tag = "bot")
Set-Location (Split-Path $PSScriptRoot -Parent)
while (Get-Process cargo, rustc -ErrorAction SilentlyContinue) { Start-Sleep 3 }
"basladi $(Get-Date -Format HH:mm:ss)" | Out-File -Encoding utf8 bot_runs_status.txt
for ($k = 1; $k -le $n; $k++) {
    Remove-Item test_log.txt -ErrorAction SilentlyContinue
    $env:RUSTCOP_BOT = '1'
    $env:RUSTCOP_MUTE = '1'  # testler her zaman sessiz
    $p = Start-Process .\target\release\rust_cop.exe -WorkingDirectory (Get-Location) -PassThru
    if (-not $p.WaitForExit(240000)) { Stop-Process -Name rust_cop -Force }
    Copy-Item test_log.txt "test_log_$tag$k.txt"
    $l = Get-Content test_log.txt -Encoding UTF8
    $civ = ($l | Select-String 'kind=CIVILIAN').Count
    $sep = ($l | Select-String '^SEP').Count
    "run$k | $($l[1]) | $($l[2]) | $(($l[4] -split '  ')[0]) | en kotu: $(($l[4] -split '  ')[2]) | >33: $(($l[4] -split '>33ms: ')[1]) | CIV=$civ SEP=$sep" | Out-File -Append -Encoding utf8 bot_runs_status.txt
}
"bitti $(Get-Date -Format HH:mm:ss)" | Out-File -Append -Encoding utf8 bot_runs_status.txt
