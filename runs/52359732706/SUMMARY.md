# Windows CI run 52359732706

Commit: 9c85488384833a776d3aa096e53b859c0dad3336  Ref: refs/heads/hardening/0.4.2

- rust: failure
- kill: failure
- widget: success
- integration: failure
- frames: failure
- perf: failure
- install: success

## rust-tests.txt
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test kill_mid_download_then_resume_gives_matching_checksum ... FAILED
---- kill_mid_download_then_resume_gives_matching_checksum stdout ----
killed at 131 MB of 300 MB after 2.3s
resume fetched 256 MB
thread 'kill_mid_download_then_resume_gives_matching_checksum' (796) panicked at crates\falcon-cli\tests\kill_resume.rs:60:5:
    kill_mid_download_then_resume_gives_matching_checksum
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.06s
error: test failed, to rerun pass `-p falcon-cli --test kill_resume`
```

## kill-test.txt
```
killed at 415 MB of 1024 MB after 2.3s
resume fetched 978 MB
thread 'kill_mid_download_then_resume_gives_matching_checksum' (4272) panicked at crates\falcon-cli\tests\kill_resume.rs:60:5:
test kill_mid_download_then_resume_gives_matching_checksum ... FAILED
    kill_mid_download_then_resume_gives_matching_checksum
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.43s
error: test failed, to rerun pass `-p falcon-cli --test kill_resume`
```

## widget-tests.txt
```
🎉 44 tests passed.
```

## integration-test.txt
```
::group::❌ browser hand-off through the real native host: a file with cookies, then an HLS video (failed)
Test failed. See exception logs above.
::group::❌ a flood of 3,000 browser requests: Falcon stays responsive (real engine, memory measured) (failed)
Test failed. See exception logs above.
::error::4 tests passed, 2 failed.
```
