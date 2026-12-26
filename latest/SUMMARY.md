# Windows CI run 51949195931

Commit: 7f41a0c2b85bc28f638497d0e69c6b43772bb08f  Ref: refs/heads/m4-advanced

- rust: success
- kill: success
- widget: success
- integration: success
- frames: success
- perf: success
- install: success

```
{
  "cold_start_ms_runs": [
    390.0,
    152.0,
    162.0,
    179.0
  ],
  "cold_start_ms_first": 390.0,
  "cold_start_ms_median": 179.0,
  "idle_working_set_mb": 145.3,
  "idle_private_mb": 112.8,
  "idle_cpu_pct_machine": 0.08,
  "idle_cpu_pct_one_core": 0.16,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 165.0,
    "working_set_mb": 157.6,
    "private_mb": 129.6,
    "idle_cpu_pct_machine": 0.1
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 151.0,
    "private_mb": 128.6,
    "idle_cpu_pct_machine": 0.16
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.359,
    "90th_percentile_frame_build_time_millis": 4.189,
    "99th_percentile_frame_build_time_millis": 15.524,
    "worst_frame_build_time_millis": 29.847,
    "missed_frame_build_budget_count": 23,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.028,
    "average_layer_cache_count": 0.0,
    "90th_percentile_layer_cache_count": 0,
    "99th_percentile_layer_cache_count": 0,
    "worst_layer_cache_count": 0,
    "average_layer_cache_memory": 0.0,
    "90th_percentile_layer_cache_memory": 0.0,
    "99th_percentile_layer_cache_memory": 0.0,
    "worst_layer_cache_memory": 0.0,
    "average_picture_cache_count": 0.0,
    "90th_percentile_picture_cache_count": 0,
    "99th_percentile_picture_cache_count": 0,
    "worst_picture_cache_count": 0,
    "average_picture_cache_memory": 0.0,
    "90th_percentile_picture_cache_memory": 0.0,
    "99th_percentile_picture_cache_memory": 0.0,
    "worst_picture_cache_memory": 0.0,
    "missed_frame_rasterizer_budget_count": 0,
    "frame_count": 2596,
    "frame_build_times": [
      6062,
      176,
      847,
      125,
      644,
      99,
      1057,
      198,
      6463,
      123,
      1569,
      152,
      1196,
      201,
      1481,
      149,
      992,
      135,
      1518,
      145,
      6059,
      92,
      1150,
      92,
      1149,
      77,
      1325,
      82,
      760,
      86,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.10s
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.52s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.76s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.53s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.89s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.73s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.49s
test checksum_list_is_used_without_a_digest ... ok
test private_repo_needs_the_token_and_checksum_is_checked ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.89s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 524 MB of 1024 MB after 3.6s
resume fetched 504 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.0s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.07s
```

## widget-tests.txt
```
🎉 27 tests passed.
```

## integration-test.txt
```
🎉 6 tests passed.
```
