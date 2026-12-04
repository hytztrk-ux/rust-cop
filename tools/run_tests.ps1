# Release derleme + iki bot testi + debug derleme (sonuçlar test_log_run1/2.txt, derleme çıktısı err.txt)
$d = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $d
"BUILD START $(Get-Date)" | Out-File -Encoding utf8 run_status.txt
cargo build --release --message-format short 2>&1 | Out-File -Encoding utf8 err.txt
"BUILD EXIT $LASTEXITCODE" | Out-File -Append -Encoding utf8 run_status.txt
if ($LASTEXITCODE -ne 0) { exit 1 }
foreach ($i in 1, 2) {
  Remove-Item test_log.txt -ErrorAction SilentlyContinue
  $env:RUSTCOP_BOT = '1'
  $env:RUSTCOP_MUTE = '1'  # testler her zaman sessiz
  $p = Start-Process .\target\release\rust_cop.exe -WorkingDirectory $d -PassThru
  if (-not $p.WaitForExit(240000)) { Stop-Process -Name rust_cop -Force }
  Remove-Item Env:\RUSTCOP_BOT
  Copy-Item test_log.txt "test_log_run$i.txt"
  "RUN $i DONE" | Out-File -Append -Encoding utf8 run_status.txt
}
cargo build --message-format short 2>&1 | Out-File -Append -Encoding utf8 err.txt
"DEBUG EXIT $LASTEXITCODE" | Out-File -Append -Encoding utf8 run_status.txt
