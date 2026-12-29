# Benchmarks

Run with `bench/compare_aria2.sh SIZE CONNECTIONS RATE_PER_CONN LATENCY_MS RUNS`
(local test server, median of runs; aria2 1.37.0 with `-x N -s N -k 1M --file-allocation=none`).

## M1 halfway (2026-12-25, Linux cloud VM, 4 cores)

| Scenario | aria2 | Falcon, same connection count | Falcon, adaptive |
|---|---|---|---|
| 512 MB, 8 connections, 10 MB/s per connection, 20 ms latency | 73.3 MB/s | 75.6 MB/s (**103%**) | 63.6 MB/s (87%) |
| 512 MB, 16 connections, 5 MB/s per connection, 40 ms latency | 72.8 MB/s | 75.1 MB/s (**103%**) | 56.9 MB/s (78%) |
| 1 GB, 8 connections, no limit (loopback, CPU bound) | 645 MB/s | 1486 MB/s (230%) | 925 MB/s (143%) |

Target: at least 95% of aria2 with the same number of connections. **Met** (103% on capped links).

Adaptive mode starts with 2 connections and doubles every 0.8 s while doubling raises the speed by 10% or more.
On a test server that caps every connection, that ramp costs time, so adaptive lands at 78–87% there.
On a real line where your own bandwidth is the limit, adaptive stops adding connections early on purpose.
Tuning the ramp is planned for M2.

## M1 end (2026-12-25, GitHub Actions windows-latest, 2 cores, no GPU)

Measured by `bench/windows_perf.ps1` on the release build (CI run 51859734136):

| Target | Result | Status |
|---|---|---|
| Cold start under 2 s | 459 ms first launch, 207 ms median of 4 | Met |
| Idle RAM under 150 MB | 109 MB working set, 87 MB private (empty list) | Met |
| Idle CPU under 5% | 0.21% of the machine (0.42% of one core) | Met |
| 1 GB kill and resume on Windows | killed at 472 MB, resumed, SHA-256 matched | Passed |

Not measured on Windows yet: the aria2 comparison (it ran on Linux), and RAM with 1,000 downloads listed (M2, with the real list view).

## M2 halfway (2026-12-26, Linux cloud VM, 4 cores): faster adaptive ramp

Adaptive mode now starts with 4 connections, measures each level for 0.45 s (the last 0.3 s, after new
connections warm up), and doubles while that raises the speed by 10% or more, or quadruples when doubling
nearly doubled the speed (servers that cap each connection).

| Scenario | aria2 | Falcon, same connection count | Falcon, adaptive |
|---|---|---|---|
| 512 MB, 8 connections, 10 MB/s per connection, 20 ms latency | 73.3 MB/s | 75.6 MB/s (103%) | 72.7 MB/s (**99%**, was 87%) |
| 512 MB, 16 connections, 5 MB/s per connection, 40 ms latency | 72.7 MB/s | 75.1 MB/s (103%) | 68.3 MB/s (**94%**, was 78%) |
| 1 GB, 8 connections, no limit (loopback, CPU bound) | 633 MB/s | 1411 MB/s (223%) | 1259 MB/s (199%) |

## 0.4.2 (2026-12-28, GitHub Actions windows-latest)

Idle use, start with 5,000 downloads, floods from the browser and a hung Falcon, compared with v0.4.0-m4 and v0.4.1:
see "Measured before and after" in [AUDIT.md](AUDIT.md). To repeat: `bench/stress.ps1`, `bench/speed.ps1` and
`bench/windows_perf.ps1`, run by the workflow `stress` (`[win-ci stress]` in the commit message). Never run them on your own PC.
