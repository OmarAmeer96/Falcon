# Windows CI run 51941046596

Commit: 2ede3fdfcb4d9296af854ed646cf8b7d12f60998  Ref: refs/heads/m4-advanced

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
    419.0,
    202.0,
    193.0,
    227.0
  ],
  "cold_start_ms_first": 419.0,
  "cold_start_ms_median": 227.0,
  "idle_working_set_mb": 142.3,
  "idle_private_mb": 109.2,
  "idle_cpu_pct_machine": 0.13,
  "idle_cpu_pct_one_core": 0.26,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 238.0,
    "working_set_mb": 160.8,
    "private_mb": 133.4,
    "idle_cpu_pct_machine": 0.16
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 150.1,
    "private_mb": 128.4,
    "idle_cpu_pct_machine": 0.21
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.706,
    "90th_percentile_frame_build_time_millis": 5.146,
    "99th_percentile_frame_build_time_millis": 22.424,
    "worst_frame_build_time_millis": 33.769,
    "missed_frame_build_budget_count": 69,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.172,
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
      8401,
      156,
      1594,
      181,
      1087,
      183,
      1620,
      152,
      937,
      5103,
      1658,
      185,
      1182,
      181,
      1611,
      180,
      1058,
      186,
      1631,
      153,
      1136,
      124,
      7512,
      123,
      1129,
      109,
      1521,
      106,
      1114,
      86,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.29s
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.52s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.81s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.88s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.74s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.49s
test checksum_list_is_used_without_a_digest ... ok
test private_repo_needs_the_token_and_checksum_is_checked ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.22s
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
killed at 478 MB of 1024 MB after 3.8s
resume fetched 564 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.3s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.44s
```

## widget-tests.txt
```
🎉 26 tests passed.
```

## integration-test.txt
```
::group::❌ the tray menu follows Falcon's theme (real Windows menu, screen capture) (failed)
Test failed. See exception logs above.
::error::4 tests passed, 1 failed.
```
