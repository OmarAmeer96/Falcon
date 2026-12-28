# Windows CI run 52381326517

Commit: 0668fd337995994e96c141e5aef8d83f91f927f9  Ref: refs/heads/hardening/0.4.2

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
    192.0,
    147.0,
    156.0,
    149.0
  ],
  "cold_start_ms_first": 192.0,
  "cold_start_ms_median": 156.0,
  "idle_working_set_mb": 141.1,
  "idle_private_mb": 112.4,
  "idle_cpu_pct_machine": 0.1,
  "idle_cpu_pct_one_core": 0.42,
  "cores": 4,
  "with_5000_downloads": {
    "start_ms": 213.0,
    "working_set_mb": 165.5,
    "private_mb": 139.6,
    "idle_cpu_pct_machine": 0.14
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 154.2,
    "private_mb": 136.1,
    "idle_cpu_pct_machine": 0.17
  }
}
```

## frames.json (5,000 downloads)
```
  "scroll_5000": {
    "average_frame_build_time_millis": 1.736,
    "90th_percentile_frame_build_time_millis": 5.39,
    "99th_percentile_frame_build_time_millis": 20.894,
    "worst_frame_build_time_millis": 24.699,
    "missed_frame_build_budget_count": 69,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.0,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.025,
    "missed_frame_rasterizer_budget_count": 0,
    "frame_count": 2596,
    "frame_build_times": [
    "frame_rasterizer_times": [
    "new_gen_gc_count": 512,
    "old_gen_gc_count": 384
  "setup": {
    "add_5000_ms": 3254,
    "rss_mb_after_scroll": 235,
    "resume_1000": {
      "call_ms": 2010,
      "most_running": 5,
      "limit": 5
  "resume_all_1000": {
    "average_frame_build_time_millis": 1.292,
    "90th_percentile_frame_build_time_millis": 3.976,
    "99th_percentile_frame_build_time_millis": 10.193,
    "worst_frame_build_time_millis": 19.137,
    "missed_frame_build_budget_count": 3,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.0,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.001,
    "missed_frame_rasterizer_budget_count": 0,
    "frame_count": 2160,
    "frame_build_times": [
    "frame_rasterizer_times": [
    "new_gen_gc_count": 440,
    "old_gen_gc_count": 250
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.76s
test startup::tests::two_failed_starts_make_a_safe_one ... ok
test result: ok. 58 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.56s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test a_killed_falcon_goes_on_where_it_was ... ok
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.74s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.60s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.39s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 27.99s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.36s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.49s
test a_failed_join_keeps_the_segments_under_a_new_name ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.02s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.08s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.47s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.17s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.49s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.52s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.50s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 414 MB of 1024 MB after 2.3s
resume fetched 652 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 10.5s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.61s
```

## widget-tests.txt
```
🎉 56 tests passed.
```

## integration-test.txt
```
🎉 6 tests passed.
```
