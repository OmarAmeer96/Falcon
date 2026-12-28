# Runs the stress tests against an installed Falcon. Only for throw-away CI machines.
param([Parameter(Mandatory)][string]$App)
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Stress tests only run on GitHub Actions.' }
$bin = "$PSScriptRoot/../engine/target/release"
$fhost = Join-Path (Split-Path $App) 'falcon-host.exe'
Start-Process -FilePath "$bin/falcon-testserver.exe" -ArgumentList '127.0.0.1:8099' -WindowStyle Hidden
Start-Sleep -Seconds 1
& "$bin/falcon-stress.exe" idle --app $App --secs 60
& "$bin/falcon-stress.exe" hung --app $App --host $fhost
& "$bin/falcon-stress.exe" flood --name 'not running, 200 at once' --app $App --host $fhost --count 200 --secs 1 --not-running
& "$bin/falcon-stress.exe" flood --name 'running, 3000 in 10 s' --app $App --host $fhost --count 3000 --secs 10
& "$bin/falcon-stress.exe" flood --name 'silent, 1000 in 10 s' --app $App --host $fhost --count 1000 --secs 10 --silent
exit 0
