# Measures cold start, idle RAM and idle CPU of the built app on Windows: with an empty list, and
# (when -Cli is given) with 1,000 downloads in the list.
# Usage: bench/windows_perf.ps1 -Exe path\to\falcon.exe [-Cli path\to\falcon-cli.exe] -OutDir ci-out
param([Parameter(Mandatory)][string]$Exe, [string]$Cli = "", [Parameter(Mandatory)][string]$OutDir)
$ErrorActionPreference = "Stop"
$bench = Join-Path $OutDir "bench"
New-Item -ItemType Directory -Force $bench | Out-Null
$env:FALCON_BENCH_DIR = $bench
$env:FALCON_DATA_DIR = Join-Path $bench "data"
$marker = Join-Path $bench "first_frame.txt"
$starts = @()
$p = $null
for ($i = 0; $i -lt 4; $i++) {
  if (Test-Path $marker) { Remove-Item $marker }
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath $Exe -PassThru
  while (-not (Test-Path $marker) -and $sw.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 5 }
  $starts += [math]::Round($sw.Elapsed.TotalMilliseconds)
  if ($i -lt 3) { Stop-Process -Id $p.Id -Force; $p.WaitForExit(15000) | Out-Null; Start-Sleep -Seconds 2 }
}
Start-Sleep -Seconds 10
$proc = Get-Process -Id $p.Id
$cpu0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep -Seconds 30
$proc.Refresh()
$cpu1 = $proc.TotalProcessorTime.TotalMilliseconds
$cores = [Environment]::ProcessorCount
$res = [ordered]@{
  cold_start_ms_runs   = $starts
  cold_start_ms_first  = $starts[0]
  cold_start_ms_median = ($starts | Sort-Object)[[int][math]::Floor($starts.Count / 2)]
  idle_working_set_mb  = [math]::Round($proc.WorkingSet64 / 1MB, 1)
  idle_private_mb      = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
  idle_cpu_pct_machine = [math]::Round(($cpu1 - $cpu0) / (30000 * $cores) * 100, 2)
  idle_cpu_pct_one_core = [math]::Round(($cpu1 - $cpu0) / 30000 * 100, 2)
  cores                = $cores
}
Stop-Process -Id $p.Id -Force; $p.WaitForExit(15000) | Out-Null; Start-Sleep -Seconds 2

if ($Cli -ne "") {
  # Same measurements with 1,000 downloads in the list.
  $data2 = Join-Path $bench "data1000"
  New-Item -ItemType Directory -Force $data2 | Out-Null
  & $Cli seed 1000 --db (Join-Path $data2 "falcon.db") --dir (Join-Path $bench "dl1000") | Out-Null
  $env:FALCON_DATA_DIR = $data2
  if (Test-Path $marker) { Remove-Item $marker }
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath $Exe -PassThru
  while (-not (Test-Path $marker) -and $sw.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 5 }
  $start1000 = [math]::Round($sw.Elapsed.TotalMilliseconds)
  Start-Sleep -Seconds 10
  $proc = Get-Process -Id $p.Id
  $c0 = $proc.TotalProcessorTime.TotalMilliseconds
  Start-Sleep -Seconds 30
  $proc.Refresh()
  $c1 = $proc.TotalProcessorTime.TotalMilliseconds
  $res["with_1000_downloads"] = [ordered]@{
    start_ms         = $start1000
    working_set_mb   = [math]::Round($proc.WorkingSet64 / 1MB, 1)
    private_mb       = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
    idle_cpu_pct_machine = [math]::Round(($c1 - $c0) / (30000 * $cores) * 100, 2)
  }
  Stop-Process -Id $p.Id -Force; $p.WaitForExit(15000) | Out-Null; Start-Sleep -Seconds 2
}
# Started with --minimized (as at Windows sign-in): Falcon lives in the tray, no window, no UI updates.
$env:FALCON_DATA_DIR = if ($Cli -ne "") { Join-Path $bench "data1000" } else { Join-Path $bench "data" }
$p = Start-Process -FilePath $Exe -ArgumentList '--minimized' -PassThru
Start-Sleep -Seconds 12
$proc = Get-Process -Id $p.Id
$c0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep -Seconds 30
$proc.Refresh()
$c1 = $proc.TotalProcessorTime.TotalMilliseconds
$res["in_tray"] = [ordered]@{
  window_visible   = ($proc.MainWindowHandle -ne 0)
  working_set_mb   = [math]::Round($proc.WorkingSet64 / 1MB, 1)
  private_mb       = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
  idle_cpu_pct_machine = [math]::Round(($c1 - $c0) / (30000 * $cores) * 100, 2)
}
Stop-Process -Id $p.Id -Force
$res | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $OutDir "perf.json")
$res | ConvertTo-Json -Depth 4
