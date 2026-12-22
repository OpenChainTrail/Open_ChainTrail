# Temporary test: one recorded Bitcoin trace is checked four times against the chain,
# without and with Electrum servers turn about. Nothing is installed and nothing is saved
# outside this folder. Each check stops by itself after 100 minutes.
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot
# Keep the computer awake while this runs (the screen may still switch off).
Add-Type -Namespace Win -Name Power -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint f);'
[void][Win.Power]::SetThreadExecutionState(0x80000001)
$servers = 'electrum.blockstream.info:50002,electrum.emzy.de:50002,electrum.bitaroo.net:50002'
$results = Join-Path $PSScriptRoot 'results.txt'
"Bitcoin facts check, timed. Started $(Get-Date -Format 'yyyy-MM-dd HH:mm')" | Set-Content $results
$n = 0
foreach ($mode in 'without', 'with', 'without', 'with') {
  $n++
  if ($mode -eq 'with') { $env:CT_ELECTRUM = $servers } else { Remove-Item Env:CT_ELECTRUM -ErrorAction SilentlyContinue }
  $env:CT_VERIFY_TRACE = '1'
  $env:CT_REQUEST_LOG = Join-Path $PSScriptRoot "requests-$n-$mode.tsv"
  $out = Join-Path $PSScriptRoot "check-$n-$mode.txt"
  $err = Join-Path $PSScriptRoot "progress-$n-$mode.txt"
  Write-Host "Check $n of 4 ($mode Electrum) started $(Get-Date -Format 'HH:mm'). This can take 20 to 90 minutes."
  $watch = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath (Join-Path $PSScriptRoot 'chaintrail.exe') `
    -ArgumentList 'btc', 'verify', 'recording.json', '--no-cache' `
    -NoNewWindow -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
  $h = $p.Handle
  if (-not $p.WaitForExit(6000000)) { $p.Kill(); $code = 'stopped at 100 minutes' } else { $code = "exit $($p.ExitCode)" }
  $secs = [int]$watch.Elapsed.TotalSeconds
  $line = "Check $n, $mode Electrum: $secs seconds, $code"
  Write-Host $line
  $line | Add-Content $results
  if (Test-Path $out) { Get-Content $out | Select-Object -Last 12 | ForEach-Object { "    $_" } | Add-Content $results }
  if (Test-Path $err) { Get-Content $err | Select-String 'answers|left alone' | ForEach-Object { "    $_" } | Add-Content $results }
  if ($n -lt 4) { Start-Sleep -Seconds 120 }
}
"Ended $(Get-Date -Format 'yyyy-MM-dd HH:mm')" | Add-Content $results
[void][Win.Power]::SetThreadExecutionState(0x80000000)
