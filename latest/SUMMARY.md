# Windows CI run 51871466998

Commit: 8a52d9d9a6b8a99950bc515d3579630eff6c9785  Ref: refs/heads/m2-app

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
    585.0,
    224.0,
    239.0,
    244.0
  ],
  "cold_start_ms_first": 585.0,
  "cold_start_ms_median": 244.0,
  "idle_working_set_mb": 128.2,
  "idle_private_mb": 106.3,
  "idle_cpu_pct_machine": 0.18,
  "idle_cpu_pct_one_core": 0.36,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 276.0,
    "working_set_mb": 141.7,
    "private_mb": 120.7,
    "idle_cpu_pct_machine": 0.08
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.877,
    "90th_percentile_frame_build_time_millis": 5.917,
    "99th_percentile_frame_build_time_millis": 22.019,
    "worst_frame_build_time_millis": 34.784,
    "missed_frame_build_budget_count": 70,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.018,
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
      9141,
      162,
      6320,
      191,
      1034,
      198,
      1732,
      202,
      932,
      198,
      1638,
      195,
      918,
      198,
      7586,
      208,
      1510,
      209,
      1857,
      180,
      1050,
      57,
      1701,
      134,
      1081,
      136,
      2599,
      6650,
      1164,
      146,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.85s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.52s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.19s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.65s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.89s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 425 MB of 1024 MB after 2.8s
resume fetched 613 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.3s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.38s
```

## widget-tests.txt
```
🎉 9 tests passed.
```

## integration-test.txt
```
::group::❌ new download, live segments, pause, resume, finish (real engine) (failed)
Test failed. See exception logs above.
::group::❌ batch into a queue that runs two at a time; reorder; light theme (failed)
Test failed. See exception logs above.
::error::0 tests passed, 2 failed.
```
