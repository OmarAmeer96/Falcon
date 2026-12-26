# Windows CI run 51883976146

Commit: ddca09f0acb391ba89690adce49451e4f8cabf9a  Ref: refs/heads/m2-app

- rust: success
- kill: success
- widget: success
- integration: failure
- frames: success
- perf: success
- install: success

```
{
  "cold_start_ms_runs": [
    748.0,
    242.0,
    257.0,
    282.0
  ],
  "cold_start_ms_first": 748.0,
  "cold_start_ms_median": 282.0,
  "idle_working_set_mb": 134.9,
  "idle_private_mb": 109.8,
  "idle_cpu_pct_machine": 0.1,
  "idle_cpu_pct_one_core": 0.21,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 290.0,
    "working_set_mb": 149.0,
    "private_mb": 125.4,
    "idle_cpu_pct_machine": 0.23
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 141.9,
    "private_mb": 124.5,
    "idle_cpu_pct_machine": 0.13
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.995,
    "90th_percentile_frame_build_time_millis": 6.408,
    "99th_percentile_frame_build_time_millis": 24.549,
    "worst_frame_build_time_millis": 38.31,
    "missed_frame_build_budget_count": 70,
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
    "frame_count": 2595,
    "frame_build_times": [
      9498,
      285,
      1783,
      199,
      1158,
      193,
      2712,
      212,
      6755,
      207,
      1708,
      192,
      1337,
      202,
      1823,
      230,
      1182,
      206,
      1903,
      223,
      1647,
      7378,
      1821,
      83,
      1331,
      136,
      1847,
      141,
      1451,
      136,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.62s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.52s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.19s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.63s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.13s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 461 MB of 1024 MB after 3.5s
resume fetched 580 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 10.9s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.02s
```

## widget-tests.txt
```
🎉 10 tests passed.
```

## integration-test.txt
```
::group::❌ batch into a queue that runs two at a time; reorder; light theme (failed)
Test failed. See exception logs above.
::error::1 test passed, 1 failed.
```
