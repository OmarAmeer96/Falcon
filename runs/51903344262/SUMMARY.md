# Windows CI run 51903344262

Commit: b737c931eb73f104dcf7836671809e25b685dd36  Ref: refs/heads/m4-advanced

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
    490.0,
    226.0,
    292.0,
    227.0
  ],
  "cold_start_ms_first": 490.0,
  "cold_start_ms_median": 292.0,
  "idle_working_set_mb": 143.9,
  "idle_private_mb": 111.1,
  "idle_cpu_pct_machine": 0.26,
  "idle_cpu_pct_one_core": 0.52,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 234.0,
    "working_set_mb": 163.4,
    "private_mb": 136.8,
    "idle_cpu_pct_machine": 0.23
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 150.4,
    "private_mb": 128.6,
    "idle_cpu_pct_machine": 0.23
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.968,
    "90th_percentile_frame_build_time_millis": 6.127,
    "99th_percentile_frame_build_time_millis": 24.525,
    "worst_frame_build_time_millis": 27.287,
    "missed_frame_build_budget_count": 65,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.022,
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
    "frame_count": 2591,
    "frame_build_times": [
      9105,
      6147,
      1485,
      152,
      1343,
      220,
      2042,
      217,
      1527,
      222,
      2189,
      227,
      1593,
      271,
      8809,
      260,
      1374,
      219,
      2178,
      210,
      1359,
      56,
      1987,
      142,
      1321,
      142,
      2155,
      6871,
      1274,
      138,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.40s
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.52s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.11s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.63s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.95s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.88s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.58s
test checksum_list_is_used_without_a_digest ... ok
test private_repo_needs_the_token_and_checksum_is_checked ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.09s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 495 MB of 1024 MB after 4.3s
resume fetched 665 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 14.2s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 14.37s
```

## widget-tests.txt
```
🎉 25 tests passed.
```

## integration-test.txt
```
🎉 4 tests passed.
```
