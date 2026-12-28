# Runs the stress tests against a Falcon folder. Only for throw-away CI machines.
# -Cli: this version has a setting for not asking about each download, which that program changes;
# older ones are told so in each request.
param([Parameter(Mandatory)][string]$App, [string]$Cli = "")
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Stress tests only run on GitHub Actions.' }
$bin = "$PSScriptRoot/../engine/target/release"
$fhost = Join-Path (Split-Path $App) 'falcon-host.exe'
Start-Process -FilePath "$bin/falcon-testserver.exe" -ArgumentList '127.0.0.1:8099' -WindowStyle Hidden
Start-Sleep -Seconds 1
& "$bin/falcon-stress.exe" idle --app $App --secs 60
& "$bin/falcon-stress.exe" hung --app $App --host $fhost
& "$bin/falcon-stress.exe" flood --name 'not running, 200 at once' --app $App --host $fhost --count 200 --secs 1 --not-running
& "$bin/falcon-stress.exe" flood --name 'running, 3000 in 10 s' --app $App --host $fhost --count 3000 --secs 10
if ($Cli) {
  # what the user can choose: browser downloads start without a window
  $data = "$env:LOCALAPPDATA/Falcon"
  Remove-Item "$data/starting" -ErrorAction SilentlyContinue # the tests above end Falcon the hard way
  & $Cli setting settings '{\"browserAsk\":false}' --db "$data/falcon.db"
  & "$bin/falcon-stress.exe" flood --name 'without asking, 1000 in 10 s' --app $App --host $fhost --count 1000 --secs 10
} else {
  & "$bin/falcon-stress.exe" flood --name 'without asking, 1000 in 10 s' --app $App --host $fhost --count 1000 --secs 10 --silent
}
exit 0
