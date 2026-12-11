# Runtime maintenance — 2026-12-10

Baseline: `8d844d1` (GPUI snapshot 0.3.16). GPUI 0.3.16 was still the latest
published snapshot when the registry was checked; kit and consumers must keep
their GPUI aliases on the same exact release.

## Confirmed defects

- Dropping an unpolled or pending loader left its key in the in-flight set.
  Repeated cancellation could exhaust all 32 request slots. Loader futures now
  own RAII claim guards before their first poll.
- Avatar requests bypassed global admission and concurrency limits. A baseline
  regression admitted 1,000 pending avatar requests; the fixed test admits 32.
  Retry bookkeeping is capped at 1,024 entries and expired after 30 seconds.
- Cancelling an async waiter released its decode permit while its blocking work
  continued. Blocking jobs now own their permits until actual completion.
- Dismissed and displaced toasts left detached expiry tasks alive. The root owns
  timers for its maximum five visible toasts and cancels them with the toast.

The three initial cancellation/admission regressions failed on the unchanged
implementation (6 passed, 3 failed), then passed after the fixes.

## Memory and allocation behavior

Downloads and disk input are capped at 32 MiB, independently checking declared
length and accumulated bytes. The buffer grows geometrically within that bound.
Source dimensions are limited to 16,384 per axis, source/RGBA buffers to 128 MiB,
and the decoder receives an allocation budget before decoding. Small valid image
fixtures exercise rejection with reduced test limits; no large allocations are
needed to test these boundaries.

RGBA conversion transfers owned pixel buffers when possible. Avatar decoding
shares encoded bytes with its pending disk write instead of duplicating them.
The normal decoded LRU budget remains 256 MiB, downloads remain capped at 12,
and blocking decodes remain capped at six.

## Dependencies and native bindings

- Reqwest 0.12.28 → 0.13.5, with the current Rustls feature.
- SHA-2 0.10.9 → 0.11.3. Golden vectors preserve existing disk-cache filenames.
- Explicit current minimums for image 0.25.10 and smallvec 1.16.6.
- Replaced Cocoa/legacy objc usage with objc2 0.6.5 and objc2-foundation 0.3.2.
  Native view/window pointers remain borrowed synchronously on GPUI's UI thread;
  safety comments document that boundary. Deprecated message syntax was removed.
- Added a tracked Cargo.lock and a Linux Woodpecker test/strict-Clippy workflow.
  Repository activation in Woodpecker is separate from defining this workflow.

## Verification

On macOS ARM64, Rust 1.100.1:

```sh
cargo test --all-features --locked -j 4
cargo clippy --all-targets --all-features --locked -j 4 -- -D warnings
cargo build --example gallery --all-features --locked -j 4
```

Results: 44 tests passed (29 unit, 15 UI integration), strict Clippy passed with
no warnings, and the gallery built. The baseline had 32 passing tests.

A background native gallery smoke also exercised all four sections, the four
theme modes, resize, toast/dialog lifecycle, Escape, hide/show, and flush. All 16
commands succeeded; the rendered input screen was inspected. The test process
was then quit through its debug bridge.

RustSec audit found no known vulnerability advisories in the resolved lockfile.
It still reports upstream maintenance advisories for paste, ttf-parser,
zbus_names, zvariant, and zvariant_derive. These originate in the current GPUI
dependency graph and are not hidden by audit exclusions.

## Limits

Tests establish the specific cancellation, admission, timer, and allocation
invariants above. They do not prove zero leaks in every codec, platform backend,
GPU driver, or consumer. Codec allocation limits are best effort. Persistent
disk-cache eviction and the caller's obligation to release retired GPU images
are separate concerns. Lower-level callers must hand claimed work to a loader;
constructing that future establishes cancellation ownership.

Primary implementation references:

- https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html
- https://docs.rs/objc2/latest/objc2/macro.msg_send.html
- https://github.com/seanmonstar/reqwest/blob/master/CHANGELOG.md
