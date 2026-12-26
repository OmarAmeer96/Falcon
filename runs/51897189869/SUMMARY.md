# Windows CI run 51897189869

Commit: e88779fb06c815ea9d7b69be29b778dad462b99f  Ref: refs/heads/m4-advanced

- rust: success
- kill: success
- widget: success
- integration: success
- frames: success
- perf: success
- install: cancelled

```
{
  "cold_start_ms_runs": [
    611.0,
    239.0,
    227.0,
    269.0
  ],
  "cold_start_ms_first": 611.0,
  "cold_start_ms_median": 269.0,
  "idle_working_set_mb": 144.3,
  "idle_private_mb": 112.7,
  "idle_cpu_pct_machine": 0.18,
  "idle_cpu_pct_one_core": 0.36,
  "cores": 2,
  "with_1000_downloads": {
    "start_ms": 314.0,
    "working_set_mb": 159.5,
    "private_mb": 131.2,
    "idle_cpu_pct_machine": 0.21
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 150.7,
    "private_mb": 129.0,
    "idle_cpu_pct_machine": 0.16
  }
}
```

## frames.json (1,000 downloads)
```
{
  "scroll_1000": {
    "average_frame_build_time_millis": 1.846,
    "90th_percentile_frame_build_time_millis": 6.091,
    "99th_percentile_frame_build_time_millis": 23.395,
    "worst_frame_build_time_millis": 31.681,
    "missed_frame_build_budget_count": 69,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.001,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.036,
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
      9720,
      5638,
      1531,
      209,
      927,
      210,
      2427,
      216,
      1111,
      194,
      1672,
      207,
      1135,
      131,
      7993,
      241,
      1534,
      220,
      1800,
      190,
      1062,
      127,
      1714,
      143,
      1213,
      54,
      7752,
      125,
      1080,
      133,
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.75s
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.52s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.04s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.60s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.87s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.53s
test checksum_list_is_used_without_a_digest ... ok
test private_repo_needs_the_token_and_checksum_is_checked ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.92s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 427 MB of 1024 MB after 2.9s
resume fetched 600 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.3s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.38s
```

## widget-tests.txt
```
🎉 25 tests passed.
```

## integration-test.txt
```
🎉 4 tests passed.
```
