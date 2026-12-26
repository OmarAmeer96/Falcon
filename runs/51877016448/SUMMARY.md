# Windows CI run 51877016448

Commit: 546e4e42a8bfffd00a8050d80badbdfa00db8edc  Ref: refs/heads/m2-app

- rust: success
- kill: success
- widget: success
- integration: failure
- frames: success
- perf: failure
- install: success

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.699,
    "90th_percentile_frame_build_time_millis": 5.302,
    "99th_percentile_frame_build_time_millis": 20.959,
    "worst_frame_build_time_millis": 38.079,
    "missed_frame_build_budget_count": 58,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.004,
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
      8156,
      163,
      1729,
      187,
      975,
      180,
      1566,
      130,
      1088,
      187,
      7392,
      183,
      1046,
      198,
      1565,
      207,
      1068,
      235,
      2039,
      247,
      1284,
      119,
      1827,
      6203,
      958,
      71,
      1781,
      114,
      1068,
      114,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.00s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.51s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.12s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.63s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.81s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 414 MB of 1024 MB after 2.5s
resume fetched 738 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 10.0s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.16s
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
