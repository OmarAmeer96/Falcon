# Windows CI run 52387963330

Commit: 5cde6406ef0b40e0bddbc253dcd710ab55944264  Ref: refs/heads/hardening/0.4.2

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
    191.0,
    146.0,
    135.0,
    146.0
  ],
  "cold_start_ms_first": 191.0,
  "cold_start_ms_median": 146.0,
  "idle_working_set_mb": 141.5,
  "idle_private_mb": 114.0,
  "idle_cpu_pct_machine": 0.09,
  "idle_cpu_pct_one_core": 0.36,
  "cores": 4,
  "with_5000_downloads": {
    "start_ms": 352.0,
    "working_set_mb": 171.1,
    "private_mb": 144.1,
    "idle_cpu_pct_machine": 0.22
  },
  "in_tray": {
    "window_visible": false,
    "working_set_mb": 156.8,
    "private_mb": 135.9,
    "idle_cpu_pct_machine": 0.03
  }
}
```

## frames.json (5,000 downloads)
```
  "scroll_5000": {
    "average_frame_build_time_millis": 1.626,
    "90th_percentile_frame_build_time_millis": 5.288,
    "99th_percentile_frame_build_time_millis": 18.372,
    "worst_frame_build_time_millis": 25.942,
    "missed_frame_build_budget_count": 36,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.0,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.001,
    "missed_frame_rasterizer_budget_count": 0,
    "frame_count": 2596,
    "frame_build_times": [
    "frame_rasterizer_times": [
    "new_gen_gc_count": 508,
    "old_gen_gc_count": 392
  "setup": {
    "add_5000_ms": 2817,
    "rss_mb_after_scroll": 233,
    "resume_1000": {
      "call_ms": 2009,
      "most_running": 5,
      "limit": 5
  "resume_all_1000": {
    "average_frame_build_time_millis": 1.343,
    "90th_percentile_frame_build_time_millis": 3.866,
    "99th_percentile_frame_build_time_millis": 11.315,
    "worst_frame_build_time_millis": 21.256,
    "missed_frame_build_budget_count": 5,
    "average_frame_rasterizer_time_millis": 0.0,
    "90th_percentile_frame_rasterizer_time_millis": 0.0,
    "99th_percentile_frame_rasterizer_time_millis": 0.001,
    "worst_frame_rasterizer_time_millis": 0.001,
    "missed_frame_rasterizer_budget_count": 0,
    "frame_count": 2158,
    "frame_build_times": [
    "frame_rasterizer_times": [
    "new_gen_gc_count": 446,
    "old_gen_gc_count": 248
```

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.31s
test startup::tests::two_failed_starts_make_a_safe_one ... ok
test result: ok. 58 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.53s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test a_killed_falcon_goes_on_where_it_was ... ok
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.70s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.60s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.39s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.19s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.68s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.10s
test a_failed_join_keeps_the_segments_under_a_new_name ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.03s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.13s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.85s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.51s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.20s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.50s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.58s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.61s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## kill-test.txt
```
killed at 417 MB of 1024 MB after 2.4s
resume fetched 646 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 10.0s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.06s
```

## widget-tests.txt
```
🎉 56 tests passed.
```

## integration-test.txt
```
🎉 6 tests passed.
```
