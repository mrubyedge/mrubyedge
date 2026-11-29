# Upstream mruby compatibility tests

[改修前の失敗・実装方針・検証結果（日本語）](COMPATIBILITY.ja.md) · [テストファイル別の結果とスキップ理由（日本語）](FILE_SUMMARY.ja.md)

`upstream/t/` contains all 48 Ruby files from
[mruby/mruby test/t at 891d1d9](https://github.com/mruby/mruby/tree/891d1d9dc90f1578eedd1003d645250d94eb07e9/test/t).
They are copied byte-for-byte, including upstream comments and conditional
tests. The full source revision is `891d1d9dc90f1578eedd1003d645250d94eb07e9`.
`upstream/LICENSE` is mruby's MIT license. `upstream/assert.rb` is retained as
the reference assertion API. The runner uses `helpers.rb` for reporting.

Every upstream file runs on the native Rust VM. Some cases check code
generation as well as execution, so the driver compiles the test sources
with the `mrbc` from the same revision. Debug information preserves the
original filenames and line numbers. On the first run, the driver fetches
mruby and its pinned compiler submodule and builds `mrbc` under
`target/mruby-spec-compiler/`. This requires Git, a C toolchain, Python 3,
Ruby and Rake. To use an existing build, set `MRUBYEDGE_SPEC_MRBC` to the
absolute path of that revision's executable.

The default native run at this revision completes all 48 files with 963
passing assertion blocks and 13 skips. The fixture and build conditions
that account for those skips are listed below.

Run from the workspace root:

```sh
# Driver self-tests (also included in normal cargo test)
cargo test -p mrubyedge --test mruby_spec

# All upstream files, with readable sequential output
cargo test -p mrubyedge --test mruby_spec -- --ignored --test-threads=1

# One file
cargo test -p mrubyedge --test mruby_spec spec_array -- --ignored --exact
```

## Generate a compatibility report

Python 3 (standard library only) and Cargo are required. From the workspace root:

```sh
# Markdown is the default; writes target/mruby-spec-report.md
python3 scripts/mruby_spec_report.py

# Alternative formats
python3 scripts/mruby_spec_report.py --format json
python3 scripts/mruby_spec_report.py --format html

# Select files, Cargo features, and a destination
python3 scripts/mruby_spec_report.py --file array --file ensure \
  --features mruby-random,mruby-regexp --output target/selected-specs.md
```

The report contains a file summary and every reached `assert` block, including
its result, failure details, and parent ID for nested assertions. It counts
`assert` blocks, not individual `assert_equal` or `assert_true` calls. Results
are `pass`, `fail`, `error`, `warn` (no assertions), `skip`, `stress` (disabled),
or `interrupted` (started but did not finish).

File status distinguishes `passed`, `failed` (completed with assertion failures
or rescued errors), `compile_error`, `runtime_error`, `panic`, `aborted`,
`timeout`, `premature_return`, and `incomplete`. After an interrupted file,
remaining tests are **unevaluated**, with no guessed count. Conditional tests
that were never entered are not counted as skips.

Each report links to raw logs and append-only JSONL events in a unique sibling
`mruby-spec-logs-*` directory. Keep this directory with the report. Markdown
contains all assertion rows; HTML groups them in expandable file sections.
JSON uses `schema_version: 1`, with `metadata`, `files`, `file_counts`, and
`assert_counts`; file entries include assertion records and log paths. All
formats record the commit, dirty state, selected features, upstream revision,
and generation time. `--no-default-features` and `--timeout SECONDS` are also
supported (30 seconds per file by default). `--source-url URL` replaces local
source links with links under an HTTP(S) base URL for published reports.

The command writes a report even when compatibility tests fail, then exits
with **1**. It exits with **0** only if all selected files pass, and **2** for
build or reporting errors. This keeps failures visible to CI. The existing
`cargo test` command remains available and does not write report files.

Reporter self-tests:

```sh
python3 -m unittest discover -s scripts -p 'test_mruby_spec_report.py'
cargo test -p mrubyedge --test mruby_spec
```

The dedicated compatibility job runs the ignored tests with the pinned
compiler. A failing assertion, unhandled error, compiler failure, VM panic,
premature VM return, or timeout produces a failed Rust test and a nonzero exit status.
Each file runs in its own child process with a fresh VM and a 30-second limit.
The runner appends an end-of-file marker in memory to detect premature returns;
the vendored files are never rewritten.

`helpers.rb` implements assertions, exception checks, floating-point comparison,
reporting, skip and stress handling. Nested assertion failures propagate to
the containing tests. The default run includes the upstream stress cases.
Set `MRUBYEDGE_SPEC_STRESS=0` for the shorter upstream mode.

## Native test fixtures and skips

`fixtures.rs` implements the host probes used by the Ruby suite. The
closure tests read the VM's actual captured environments, including a Rust
closure with an owned capture. The unavailable-method probes install real
methods and test lookup, aliasing, visibility and invocation. GC stress
cases run against the VM's live object counts.

Six assertions directly inspect the C implementation. Their reports include
the reason for the skip.

| File and probe | Why it is specific to C mruby |
| --- | --- |
| `array.rb` · `AryShared.copy_ptr_null?` | Inspects the shared-buffer pointer returned by `mrb_ary_make_shared_copy`. Rust arrays own their backing storage. |
| `env.rb` · `__env_shutdown_svar` | Inspects the window between environment detachment and an `mrb_close` atexit callback under `MRB_GC_STRESS`. |
| `env.rb` · `__env_set_bidx_eval_count` | Counts side effects while evaluating a C preprocessor macro argument. |
| `gc.rb` · `__gc_add_region_undersized` | Supplies a misaligned raw heap region to the C allocator. |
| `string.rb` · `Mrbtest.nofree_cstr?` | Examines ownership and NUL termination of a static C string buffer. |
| `vformat.rb` · `TestVFormat` | Calls the C variadic `mrb_vformat` interface. |

The upstream suite also gates cases on the build configuration. The default
VM provides Float and SystemCallError, uses fixed-width integers, and builds
without the optional mruby refinements feature. The report records each
upstream skip separately.

The file-by-file host-service audit covers the native harness and a Wasm
embedder. [WASI requirements](WASI.md)

To verify the imported test contents:

```sh
cd mrubyedge/tests/mruby_spec/upstream
shasum -a 256 -c SHA256SUMS
```

When updating upstream, replace the entire `upstream/t/` directory from an
explicit commit, refresh the license and assertion reference, update
`SHA256SUMS`, the revision above and `REVISION` in
`scripts/mruby_spec_compiler.py`, and keep the file list in
`../mruby_spec.rs` in sync. Do not edit imported test bodies to make them pass.

## GitHub Actions

The normal mruby/edge CI explicitly filters out the upstream spec cases and
the report-driver test module (`--skip spec_ --skip mruby_spec::`). Run the
compatibility suite separately with the report command above.

`mruby-spec.yml` runs separately on relevant pull requests, pushes to master,
and manual dispatch. It uses the default Cargo features, writes Markdown to
the workflow summary, and uploads the report and logs as an artifact.
Compatibility failures and build or reporting errors fail the job. The
reporting self-tests run here.

`mruby-spec-deploy.yml` runs after each push to master (including PR merges),
or manually on master. It generates HTML using the same default features and
accepts compatibility failures, then syncs the report and stable logs into
`mrubyedge/mruby-spec` on `main` under `docs/`. Source links identify the exact
tested commit. The published URL is `https://mrubyedge.github.io/mruby-spec/`.

Set the `MRUBY_SPEC_DEPLOY_KEY` Actions secret in `mrubyedge/mrubyedge` to the
private SSH key whose public key is registered as a deploy key with write
access in `mrubyedge/mruby-spec`. The target repository publishes `main:/docs`
through GitHub Pages (Deploy from a branch). The generated `.nojekyll` file
allows the HTML and logs to be served directly. Target branch rules must allow
the deploy key to push. A rejected push fails the job; pushes are never forced.

Publishing runs are serialized and skip results if master has already advanced.
Only the destination repository receives generated commits. Its `docs/` is
managed by the publisher; other files, including workflows, are preserved.
The checkout containing SSH credentials is outside the cached target directory.
HTML and logs are also uploaded as the `mruby-spec-html` artifact.

The old self-committing workflow has been removed. `docs.yml` publishes rustdoc
independently on relevant master pushes and supports manual publication. The
old `/mrubyedge/mruby-spec/` page redirects to the new site.

### HTML report interface

The HTML report includes file and assertion progress bars, links to the tested
mrubyedge commit, file-name search, result filters, and collapsible assertion
details. The overall totals remain unchanged when filtering. The assertion
percentage uses only reached assert blocks; unevaluated assertions have an
unknown count and are not treated as passed or skipped.

Styles and filtering logic live in `scripts/mruby_spec_report/` and are embedded
into the generated HTML, with no external libraries or network dependencies.
The page follows the system light/dark preference and adapts to narrow screens.
Without JavaScript, all file details and links remain accessible.
