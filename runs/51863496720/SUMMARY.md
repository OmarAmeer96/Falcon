# Windows CI run 51863496720

Commit: d9a92a6ae89759dcd7b07c81d1b8aec8a1d190ec  Ref: refs/heads/m1-engine

- widget: success
- kill: success
- install: success
- perf: success
- rust: success
- integration: success

```
{
  "cold_start_ms_runs": [
    525.0,
    205.0,
    202.0,
    211.0
  ],
  "cold_start_ms_first": 525.0,
  "cold_start_ms_median": 211.0,
  "idle_working_set_mb": 109.5,
  "idle_private_mb": 86.8,
  "idle_cpu_pct_machine": 0.08,
  "idle_cpu_pct_one_core": 0.16,
  "cores": 2
}
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.38s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.49s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 498 MB of 1024 MB after 3.1s
resume fetched 662 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 10.6s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.80s
```

## widget-tests.txt
```
🎉 1 test passed.
```

## integration-test.txt
```
🎉 1 test passed.
```
