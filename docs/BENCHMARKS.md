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

Not measured yet (need the Windows app, M1 second half): idle RAM, idle CPU, cold start.
