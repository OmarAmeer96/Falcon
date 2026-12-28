# Download speed of two builds of falcon-cli, in turn, from the same local server.
param([Parameter(Mandatory)][string]$Old, [Parameter(Mandatory)][string]$New, [Parameter(Mandatory)][string]$Server, [int]$Runs = 7)
$ErrorActionPreference = "Stop"
$srv = Start-Process -FilePath $Server -ArgumentList '127.0.0.1:8098' -WindowStyle Hidden -PassThru
Start-Sleep -Seconds 1
$work = Join-Path ([IO.Path]::GetTempPath()) "falcon-speed-$PID"
# name, size, query: one file as fast as it goes, a line of 5 MB/s per connection, and a small file
$cases = @(@("fast", 1073741824, ""), @("limited", 209715200, "&rate=5000000&latency_ms=30"), @("small", 5242880, ""))
$median = { param($x) ($x | Sort-Object)[[int][math]::Floor($x.Count / 2)] }
try {
  foreach ($c in $cases) {
    $t = @{ old = @(); new = @() }
    for ($i = 0; $i -le $Runs; $i++) {
      foreach ($who in "old", "new") {
        New-Item -ItemType Directory -Force $work | Out-Null
        $exe = if ($who -eq "old") { $Old } else { $New }
        $sw = [Diagnostics.Stopwatch]::StartNew()
        & $exe add "http://127.0.0.1:8098/file?size=$($c[1])&seed=77$($c[2])" --dir $work --db "$work/x.db" --connections 8 --quiet | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "$who failed" }
        if ($i -gt 0) { $t[$who] += $sw.Elapsed.TotalSeconds } # the first round only warms up
        Remove-Item -Recurse -Force $work
      }
    }
    $o = & $median $t.old; $n = & $median $t.new
    "SPEED " + ([ordered]@{ case = $c[0]; old_mb_s = [math]::Round($c[1] / 1MB / $o, 1); new_mb_s = [math]::Round($c[1] / 1MB / $n, 1); change_percent = [math]::Round(($o / $n - 1) * 100, 1) } | ConvertTo-Json -Compress)
  }
} finally { Stop-Process -Id $srv.Id -Force }
