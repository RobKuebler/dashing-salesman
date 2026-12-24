# 01: Packaging trial

**Spec:** [sections 2 and 3](../../tsp-solver/spec.md) (Ctrl-C). Reasons: design ticket [04](../../tsp-solver/issues/04-packaging.md).

**What to build:** A user can install a wheel on any of the four platforms, import `dashing_salesman` and call one dummy method. The method runs long enough to be interrupted with Ctrl-C. This tests the riskiest packaging assumptions before any solver code depends on them.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Two crates exist: `dashing-salesman` in pure Rust, and the thin binding `dashing-salesman-python`, which is marked as not published. Licence, minimum versions and release profile are as in section 2.
- [x] The dummy method takes a NumPy array and returns one, so rust-numpy is really tested with `abi3` and `abi3t`.
- [x] GitHub Actions builds `cp311-abi3` and `cp315-abi3.abi3t` wheels for Linux x86-64, Linux ARM64, macOS ARM64 and Windows x86-64, plus a source distribution.
- [x] That workflow installs each finished wheel and runs the Python tests against it, on all four platforms. It is started by hand or for a release, not on every push.
- [x] On every push, Rust and Python tests run on Linux x86-64 in at most 5 minutes.
- [x] The dummy method runs on a worker thread with a stop flag, with the GIL released while the calling thread waits. Ctrl-C raises `KeyboardInterrupt` promptly, and a test proves it.
- [x] It is written down whether older pip versions accept or skip the `abi3t` wheel. If any of the three assumptions in section 2 fails, the finding and a proposed change to the wheel plan are added under `## Comments`.
- [x] Nothing is published or reserved on PyPI or crates.io.

## Comments

**2026-12-24, findings.** Tested on Linux x86-64 with the finished wheels. The runs on GitHub are below.

All three assumptions in section 2 hold, so the wheel plan stays as it is:

- **rust-numpy with `abi3`:** works. The `cp311-abi3` wheel passes the Python tests on 3.11 (with NumPy 1.23.2, the oldest we allow), 3.13 and 3.14. The `cp315-abi3.abi3t` wheel passes on 3.15.3 and on free-threaded 3.15t (3.15.0rc2), and importing it does not switch the GIL back on.
- **Ctrl-C:** a SIGINT from another process raised `KeyboardInterrupt` after 28 ms. The binding checks every 50 ms.
- **Older pip versions and the `abi3t` wheel:**

| Python | pip | What happens |
|---|---|---|
| 3.13 | 23.3.2 to 26.3.1 | takes the `cp311-abi3` wheel, not disturbed by the other one |
| 3.15 | 25.3 to 26.3.1 | accepts the `abi3t` wheel |
| 3.15t | 26.1 and newer | accepts it |
| 3.15t | 25.3 to 26.0.1 | skips it, and would build the source distribution, which needs Rust |
| 3.15 and 3.15t | 25.0 and older | pip itself crashes on Python 3.15 |

Python 3.15.0 already comes with pip 26.2.1, so only users who downgrade pip on a free-threaded Python are affected.

**Also good to know**

- Linux wheels are linked with zig instead of being built in a manylinux container. All four platforms then use the same commands, and the Linux build also runs on a developer's machine.
- Shells start background jobs with SIGINT ignored. Python then ignores Ctrl-C too, so the Ctrl-C test sets Python's handler itself.
- For uv, a plain `3.15` can mean the free-threaded build. The wheel workflow therefore asks for `3.15+gil`, which uv finds but does not download.

**2026-12-24, runs on GitHub** (commit `d5cb1fc`)

- **[Every push](https://github.com/RobKuebler/dashing-salesman/actions/runs/51474492628):** passed in 67 seconds with an empty cache.
- **[Wheels](https://github.com/RobKuebler/dashing-salesman/actions/runs/51474492133):** Linux x86-64, Linux ARM64 and Windows x86-64 built both wheels and passed the tests on 3.11, 3.14, 3.15 and 3.15t. The source distribution passed on 3.13.
- **Not confirmed:** macOS ARM64 was still waiting for a runner. The user decided to close the ticket anyway and will report it if that job fails.

**2026-12-24, macOS confirmed** (commit `ed1acde`): macOS ARM64 builds both wheels too. On [all four platforms](https://github.com/RobKuebler/dashing-salesman/actions/runs/51666620417), the tests pass on 3.11 with NumPy 1.23.2, 3.14, 3.15 and 3.15t. The source distribution passes on 3.13.
