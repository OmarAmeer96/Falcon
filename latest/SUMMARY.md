# Windows CI run 51884970000

Commit: d2bb9936a861df1a7c19bd59eb2bd82135098415  Ref: refs/heads/m3-browser

- rust: success
- kill: success
- widget: success
- integration: cancelled
- frames: skipped
- perf: skipped
- install: skipped

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.70s
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.51s
test checksum_is_verified ... ok
test adaptive_download_matches_checksum_and_uses_several_connections ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.75s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.58s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.91s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.77s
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
killed at 447 MB of 1024 MB after 2.7s
resume fetched 702 MB
checksum OK (f21381152d54c22d761086d40b943e9d522801b0fa3d83ad0fc9b17c37d5474c), total 9.5s
test kill_mid_download_then_resume_gives_matching_checksum ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.62s
```

## widget-tests.txt
```
🎉 17 tests passed.
```

## integration-test.txt
```
::group::❌ batch into a queue that runs two at a time; reorder; light theme (failed)
Test failed. See exception logs above.
```
