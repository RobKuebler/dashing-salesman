# 26: Release version one

**Spec:** [sections 2 and 11](../../tsp-solver/spec.md). Reasons: design tickets [04](../../tsp-solver/issues/04-packaging.md) and [23](../../tsp-solver/issues/23-package-name.md).

**What to build:** `pip install dashing-salesman` and `cargo add dashing-salesman` give users version one. This needs a human for the PyPI and crates.io accounts and for the final decision to publish. An agent can prepare everything else.

**Blocked by:** 24, 25

**Status:** ready-for-human

- [ ] The long version of the tests, with many more instances, passes.
- [ ] The Python tests pass against the finished wheels on all four platforms, with both wheels each.
- [ ] The full release gate passes with the final wheel, not an earlier build: coordinates, asymmetric, several cores, exact solve and lower bound.
- [ ] The published benchmark numbers match that run.
- [ ] Trusted publishing from GitHub Actions is set up on PyPI, and `dashing-salesman-python` cannot be published to crates.io.
- [ ] The user has approved publishing. A published version cannot be replaced, only withdrawn.
- [ ] After publishing, a clean install from PyPI and from crates.io solves a small example.
- [ ] The released wheel is kept as the comparison version for the quick benchmark.

## Comments

**2026-12-24, prepared without publishing.** Nothing was published, reserved, tagged or set up, and no GitHub workflow was started.

**Prepared**

- **PyPI:** `wheels.yml` has a `publish` job (trusted publishing, no token). It runs only for a published GitHub release, after all wheel jobs and the source distribution passed, and uploads the files those jobs tested. It stops if the tag is not the workspace version (`.github/check_release_tag.py`, with or without a leading `v`).
- **Long tests:** starting `Tests` by hand runs it with `DASHING_SALESMAN_TEST_REPEATS=50`, with a limit of 90 minutes.
- **crates.io:** `cargo publish --dry-run -p dashing-salesman-python` refuses the binding (`package.publish` must be set to `true`). The dry run of `dashing-salesman` packages and builds it.
- Checked with `actionlint` and the new script's tests only. The `publish` job and the long run have never run on GitHub.

**Steps only you can do, in this order**

1. **Decide the version.** It is still `0.0.0`, and the tag check would let `v0.0.0` through. Set it in `Cargo.toml` under `[workspace.package]`, run `cargo update --workspace` so that `Cargo.lock` follows, and push to `main`.
2. **Finish the open boxes above on that commit.** On GitHub under Actions, run `Tests` and `Wheels` with "Run workflow" on `main`. Starting `Wheels` by hand never publishes. Then run the release gate.
3. **PyPI:** create the account and turn on two-factor authentication. Under your account's [Publishing](https://pypi.org/manage/account/publishing/) page, add a pending GitHub publisher:

   | Field | Value |
   |---|---|
   | PyPI Project Name | `dashing-salesman` |
   | Owner | `RobKuebler` |
   | Repository name | `dashing-salesman` |
   | Workflow name | `wheels.yml` |
   | Environment name | `pypi` |

   A pending publisher does not reserve the name. Until the first upload, someone else can still take it.
4. **GitHub environment `pypi`:** the first run creates it if it is missing. If your plan lets you configure it (on GitHub Free only public repositories can), you may limit it to release tags.
5. **crates.io:** sign in, verify your email address under Account Settings, and create an API token that may publish new crates. The first publish of a crate needs a token.
6. **Know what becomes public.** Publishing puts the source code on PyPI and crates.io, even while the repository is private. PyPI's attestations also record the repository and workflow in a public log. The `Repository` link in the package data leads nowhere for others while the repository is private.
7. **Approve and create the release.** This is the point of no return. On GitHub, draft a release with a new tag `v<version>` on `main` and publish it. That starts `Wheels`, and its last job uploads to PyPI.
8. **crates.io:** in a clean checkout of that tag, run `cargo login`, then `cargo publish --locked -p dashing-salesman`. Revoke the token afterwards.
9. **Check both installs** in an empty folder: `pip install dashing-salesman` in a new environment, and `cargo add dashing-salesman` in a new project, each solving a small example.
10. **Keep the released wheel** for the quick benchmark (`pip download --no-deps dashing-salesman==<version>`).
