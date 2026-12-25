# Windows CI run 51859734136

Commit: a3226afcb62e120b1c9c3678604a8dd6d3433095  Ref: refs/heads/m1-engine

- integration: success
- widget: success
- perf: success
- kill: success
- install: success
- rust: success

```
{
  "cold_start_ms_runs": [
    459.0,
    207.0,
    196.0,
    191.0
  ],
  "cold_start_ms_first": 459.0,
  "cold_start_ms_median": 207.0,
  "idle_working_set_mb": 109.2,
  "idle_private_mb": 86.6,
  "idle_cpu_pct_machine": 0.21,
  "idle_cpu_pct_one_core": 0.42,
  "cores": 2
}
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.74s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.73s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 472 MB of 1024 MB after 3.2s
resume fetched 569 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.5s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.63s
```

## widget-tests.txt
```
🎉 1 test passed.
```

## integration-test.txt
```
🎉 1 test passed.
```
