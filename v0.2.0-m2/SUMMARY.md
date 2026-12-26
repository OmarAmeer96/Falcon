# Windows CI run 51888581703

Commit: 6119de91186d6b3e7575210d1025e338752d0158  Ref: refs/heads/m2-app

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
    683.0,
    265.0,
    230.0,
    276.0
  ],
  "cold_start_ms_first": 683.0,
  "cold_start_ms_median": 276.0,
  "idle_working_set_mb": 135.6,
  "idle_private_mb": 107.9,
  "idle_cpu_pct_machine": 0.18,
  "idle_cpu_pct_one_core": 0.36,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 303.0,
    "working_set_mb": 156.4,
    "private_mb": 132.8,
    "idle_cpu_pct_machine": 0.26
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 140.8,
    "private_mb": 123.5,
    "idle_cpu_pct_machine": 0.26
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 2.029,
    "90th_percentile_frame_build_time_millis": 6.388,
    "99th_percentile_frame_build_time_millis": 23.701,
    "worst_frame_build_time_millis": 38.31,
    "missed_frame_build_budget_count": 71,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.015,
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
    "frame_count": 2594,
    "frame_build_times": [
      8808,
      174,
      1506,
      191,
      1065,
      184,
      1811,
      182,
      1210,
      5968,
      2090,
      202,
      1112,
      195,
      1737,
      194,
      1111,
      195,
      2172,
      205,
      1282,
      139,
      7995,
      134,
      1607,
      149,
      1658,
      169,
      1400,
      132,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.80s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.51s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.24s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.63s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.91s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 455 MB of 1024 MB after 3.3s
resume fetched 589 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.6s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.74s
```

## widget-tests.txt
```
🎉 11 tests passed.
```

## integration-test.txt
```
🎉 2 tests passed.
```
