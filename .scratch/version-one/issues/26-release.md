# 26: Release version one

**Spec:** [sections 2 and 11](../../tsp-solver/spec.md). Reasons: design tickets [04](../../tsp-solver/issues/04-packaging.md) and [23](../../tsp-solver/issues/23-package-name.md).

**What to build:** `pip install dashing-salesman` and `cargo add dashing-salesman` give users version one. This needs a human for the PyPI and crates.io accounts and for the final decision to publish. An agent can prepare everything else.

**Blocked by:** 24, 25

**Status:** resolved

- [ ] The long version of the tests, with many more instances, passes.
- [x] The Python tests pass against the finished wheels on all four platforms, with both wheels each.
- [ ] The full release gate passes with the final wheel, not an earlier build: coordinates, asymmetric, several cores, exact solve and lower bound.
- [x] The published benchmark numbers match that run.
- [x] Trusted publishing from GitHub Actions is set up on PyPI, and `dashing-salesman-python` cannot be published to crates.io.
- [x] The user has approved publishing. A published version cannot be replaced, only withdrawn.
- [x] After publishing, a clean install from PyPI and from crates.io solves a small example.
- [x] The released wheel is kept as the comparison version for the quick benchmark.

## Comments

**2026-12-24, prepared without publishing.** Nothing was published, reserved, tagged or set up, and no GitHub workflow was started.

**Prepared**

- **PyPI:** `wheels.yml` has a `publish` job (trusted publishing, no token). It runs only for a published GitHub release, after all wheel jobs and the source distribution passed, and uploads the files those jobs tested. It stops if the tag is not the workspace version (`.github/check_release_tag.py`, with or without a leading `v`).
- **Long tests:** starting `Tests` by hand runs it with `DASHING_SALESMAN_TEST_REPEATS=50`, with a limit of 90 minutes.
- **crates.io:** `cargo publish --dry-run -p dashing-salesman-python` refuses the binding (`package.publish` must be set to `true`). The dry run of `dashing-salesman` packages and builds it.
- Checked with `actionlint` and the new script's tests only. The `publish` job and the long run have never run on GitHub.

**Steps only you can do, in this order**

1. **Decide the version.** It is still `0.0.0`, and the tag check would let `v0.0.0` through. Set it in `Cargo.toml` under `[workspace.package]`, run `cargo update --workspace` so that `Cargo.lock` follows, and push to `main`.
2. **Test and measure that commit.** This is for the boxes on the long tests, the wheels and the gate. On GitHub under Actions, run `Tests` and `Wheels` with "Run workflow" on `main`. Starting `Wheels` by hand never publishes. Put the `cp311-abi3` wheel of the run's `linux-x86-64` files in an empty `dist/` and run the release gate (section 11 of the spec) with nothing else running:

   ```bash
   systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel dist/dashing_salesman-*.whl
   ```

   Publishing the release builds the wheels again from the same code. The uploaded files pass the Python tests, but they are not the very file the gate measured. If that is not enough for the gate's box, run the gate again on the released wheel; a failure then means withdrawing the version.
3. **Put the gate's numbers in the README** and settle its `TODO` notes. Push, and run `Tests` and `Wheels` again on the new commit. The gate need not run again if only documents changed.
4. **PyPI:** create the account, verify your email address and turn on two-factor authentication. Under your account's [Publishing](https://pypi.org/manage/account/publishing/) page, add a pending GitHub publisher:

   | Field | Value |
   |---|---|
   | PyPI Project Name | `dashing-salesman` |
   | Owner | `RobKuebler` |
   | Repository name | `dashing-salesman` |
   | Workflow name | `wheels.yml` |
   | Environment name | `pypi` |

   A pending publisher does not reserve the name. Until the first upload, someone else can still take it.
5. **GitHub environment `pypi`:** the first run creates it if it is missing. If your plan lets you configure it (on GitHub Free only public repositories can), you may limit it to release tags.
6. **crates.io:** sign in, verify your email address under Account Settings, and create an API token that may publish new crates. The first publish of a crate needs a token.
7. **Know what becomes public.** Publishing puts the source code on PyPI and crates.io, even while the repository is private. PyPI's attestations also record the repository and workflow in a public log. The `Repository` link in the package data leads nowhere for others while the repository is private.
8. **Approve and create the release.** This is the point of no return. On GitHub, draft a release with a new tag `v<version>` on `main` and publish it. That starts `Wheels`, and its last job, `publish`, uploads to PyPI. Wait for the whole run to pass before the next step. If the tag was wrong, delete the release and the tag and start this step again; if the upload failed because of the PyPI settings, correct them and re-run the failed job.
9. **crates.io:** in a clean checkout of that tag, run `cargo login`, then `cargo publish --locked -p dashing-salesman`. Revoke the token afterwards.
10. **Check both installs** in an empty folder: `pip install dashing-salesman` in a new environment, and `cargo add dashing-salesman` in a new project, each solving a small example.
11. **Keep the released wheel** for the quick benchmark (`pip download --no-deps dashing-salesman==<version>`).

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). The release is blocked: the coordinates gate (ticket 12) and the asymmetric gate (ticket 20) do not pass. Exact solve, several cores and lower bound pass. This was not the final wheel, so the release gate still has to run on that one. Nothing was published.

**2026-12-26.** The user ignores one failing case of the asymmetric gate for now: stilt1000.20, fixed start and end, 10 s ([ticket 28](../../closing-the-gaps/issues/07-stilt-fixed-ends.md)).

**2026-12-26.** The user also accepts the misses of the coordinates gate for now ([ticket 29](../../closing-the-gaps/issues/01-coordinates-gate-misses.md)).

**2026-12-26, exceptions for the release.** The user wants to release now:

- The gate misses of tickets [28](../../closing-the-gaps/issues/07-stilt-fixed-ends.md) and [29](../../closing-the-gaps/issues/01-coordinates-gate-misses.md) do not block the release. Both tickets stay open.
- No more test or gate runs by hand, including the long tests. The gate runs of 2026-12-26, [coordinates](../results/2026-12-26-gate-coordinates.md) and [asymmetric](../results/2026-12-26-gate-asymmetric-final.md), count although they measured an earlier wheel. No source file of either package has changed since.

**2026-12-26, 1.0.0 is on PyPI.** Released from `6c70378` as GitHub release `v1.0.0` ([run](https://github.com/RobKuebler/dashing-salesman/actions/runs/51939696572)): wheels and source distribution built, tested and uploaded. A clean install of `dashing-salesman==1.0.0` on Linux x86-64 solved a four-city example. Open: publishing to crates.io, the install check from there, and keeping the released wheel for the quick benchmark.

**2026-12-26, 1.0.0 is on crates.io.** `dashing-salesman` published from tag `v1.0.0` (`6c70378`). `cargo add dashing-salesman@=1.0.0` in a new project solved the same four-city example. Still open: keeping the released wheel for the quick benchmark.

**2026-12-26, resolved.** The released Linux x86-64 `cp311-abi3` wheel (sha256 `86888b72ac1c85d8…`) is in `.scratch/tsp-solver/bench/work/released/`, which Git ignores. The quick benchmark compares commits, so for it version one is the tag `v1.0.0`. The two unchecked boxes, the long tests and a gate run on the final wheel, were skipped at the user's request.

**2026-12-26, 1.0.1 of the crate is on crates.io,** so that its page shows the crate's own README. Published from `b8a904f`. Only the crate's version changed: PyPI stays at 1.0.0, and there is no tag or GitHub release. The next full release must remove the `version` line in `dashing-salesman/Cargo.toml`.
