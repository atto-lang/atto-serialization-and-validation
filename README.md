> **AI agent instructions (organization-wide):** Before working on code, issues, or pull requests, read and follow the [organization `AGENTS.md`](https://github.com/atto-lang/.github/blob/main/AGENTS.md), including its **merge-first stealth-development policy**. Honor any repository-local `AGENTS.md`, explicit holds, and GitHub-enforced rules.

# atto-serialization-and-validation

Serialization, schema validation, and interoperable data formats for AttoLang.

## Naming migration and language authority

This repository is maintained at [atto-lang/atto-serialization-and-validation](https://github.com/atto-lang/atto-serialization-and-validation); use `https://github.com/atto-lang/atto-serialization-and-validation.git` for Git remotes and canonical `.atto` source examples. The normative language contract is [atto-spec](https://github.com/atto-lang/atto-spec), with executable guest evidence tracked by [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance). Follow current ownership, borrowing, effects, actor, and syntax rules there; do not infer implemented features from a README or unexecuted CI.

For a `.atto` source, an extensionless relative import selects only a `.atto` file.
The codec sources name their existing `.ores` dependencies explicitly. Running
those mixed-source cases requires a compiler with legacy imports enabled.

## Purpose

Encoding/decoding contracts, schema evolution, validation, and cross-backend wire compatibility.

## API and contract expectations

- Expose general-purpose interfaces that are usable without an Atto commercial account.
- Document data/ownership semantics, error behavior, and supported runtimes.
- Keep protocol and serialization details portable across relevant AttoLang backends.

## Development and testing

Use checked-in implementation and CI for actual commands. Add behavior-focused tests, including negative cases and lifecycle edge cases; distinguish local unit tests from executed multi-backend conformance.

## Project status

This describes intended scope, not a verified feature matrix. Consult the source tree and exact-commit CI results for implementation status.

## Ecosystem

- [AttoLang](https://github.com/atto-lang)
- [Language specification](https://github.com/atto-lang/atto-spec)
- [Cross-platform conformance](https://github.com/atto-lang/atto-platform-conformance)

## Repository ownership and contribution routing

**Belongs here:** Portable JSON/wire codecs, schema validation, strict parse/emit contracts and versioned data formats.

**Belongs elsewhere:** Language data types in atto-spec; RPC transport in atto-rpc; server applications in example repos.

**Security and portability boundary:** Bound recursion/size, reject malformed or ambiguous inputs, enforce explicit discriminants and ownership; don't deserialize host capabilities or closures.

- `src/core/value.ores` — shared closed dynamic wire-value model.
- `src/core/options.atto` — bounded decode/encode policies and structured errors.
- `src/json/json.atto` — byte-oriented JSON encode/decode, Unicode escape handling, strict UTF-8 validation, duplicate-key policy, depth/size/container limits, and incremental chunk feeding.
- `src/json/channel.ores` — native `Future`/`async` channel adapter using `nb readch`; only byte data crosses the channel boundary.
- `src/messagepack/messagepack.atto` — native MessagePack signed-int64/bounded-uint64/string/binary/array/general-map/extension encode/decode.
- `src/cbor/cbor.ores` — native definite-length CBOR signed-int64/bounded-uint64/text/bytes/array/general-map/bool/null encode/decode.
- `src/protobuf/wire.ores` — native Protobuf field-key/varint/fixed32/fixed64/length-delimited wire encode/decode with exact raw uint64-varint unknown-field preservation. New constructor snapshots and output preflight are under review.
- `src/protobuf/zorde.ores` — report-only schema-field admission with bounded budgets and explicit unknown field policy, not a typed proof.
- `src/validation/validation.ores` — reflection-free validation rules, bounded error collection, object schemas, type/length/item/numeric checks, ASCII/email/UUID/URL checks, uniqueness, unknown-field policy, and `ValidValue` typestate wrappers.
- `src/schema/metadata.ores` + `src/schema/object_codec.ores` — compiler-generated static field metadata and metadata-driven validated JSON object projection.
- native AttoLang tests under `tests/`.
AttoLang is the canonical project name; new source, examples and documentation use `.atto` and the `atto-lang` repository organization. This README defines scope, not feature readiness.

**Acceptance:** name exact source SHA/tree, runtime/toolchain, positive and negative checks and execution receipt before claiming support. Host-only tests and empty CI steps do not prove guest execution.

## Legacy provenance and transfer verification

The historical predecessor was `ores-truffle-oreslang/oreslang-serialization-and-validation`. This repository is maintained in `atto-lang`; matching names or imported history do not establish preserved numeric repository identity or code parity. Preserve working legacy `.ores` inputs and historical package/CLI aliases until compiler-backed replacements and consumers are verified. New source follows canonical `.atto` contracts.

Portable structured serialization, typed validation and deterministic compatibility tests belong here; managed ingestion and production database administration do not. [atto-lang](https://github.com/atto-lang) maintains language, portable libraries and tooling; [atto-co](https://github.com/atto-co) separately governs commercial deployment, tenant infrastructure, identity, marketplace and billing. Any further original-ID transfer or commercial carve-out requires separate owner authorization and independent security review. This document authorizes no transfer or private-source mirror.

Before an authorized transfer, coordinate in [migration issue #26](https://github.com/ores-truffle-oreslang/.github/issues/26) and review the authorized runbook. Record source/target administrators, numeric ID, exact SHA/tree, history, visibility, access, rulesets, open PRs/issues, releases, packages, consumers, CI/billing/runners, secrets, deploy keys, apps, webhooks, Pages and rollback ownership. Verify unchanged ID/history/tree and restored controls afterward; execute exact-head tests before changing consumers. Zero-step jobs are NOT_EXECUTED; host-only and source-free checks do not certify compiled guest execution or production capabilities.

## Codec hardening

- [Dynamic map-key complexity budget](docs/MAP_KEY_COMPLEXITY_BUDGET.md) — candidate native codec contract; consult exact-head execution evidence before claiming support.
## Actor DATA host references

See [bounded Rust reference models](docs/ACTOR_DATA_HOST_REFERENCES.md). These are host test artifacts, not production codecs or compiled AttoLang guest support.

## Tagged JSON and portable wire host reference

### Deliberate fail-closed baseline

Exact wire semantics are preferred over lossy coercion. The current baseline therefore rejects features whose exact primitive/runtime representation has not landed yet:

- MessagePack float32/float64 markers and uint64 values above signed AttoLang `int` when materialization is requested;
- CBOR float16/32/64, tags, indefinite-length items, and uint64 values above signed AttoLang `int`;
- deprecated Protobuf group wire types.

Protobuf wire-type-0 values above signed `int` are still accepted and preserved as exact raw varint bytes so unknown fields round-trip without narrowing.

These cases return explicit codec errors rather than silently narrowing values. Generated typed codec support can extend them as exact unsigned-64 and float-bit primitives become available.

## Protobuf interoperability trust boundaries

[Protobuf wire + Zorde + WIT + TypeSpec/JSON Schema contract](docs/PROTOBUF-WIRE-ZORDE-INTEROP.md) and [source-local native runner runbook](docs/PROTOBUF-SOURCE-LOCAL-NATIVE-RUNBOOK.md) records the independent JSON-envelope authorities, proposed WIT ABI, reserved descriptor tags, mutable ownership limitations, and required source-local conformance gates. All new native/contract tests are authored but remain **unexecuted** until actual runner receipts are available.

## Running native tests

```sh
ORESLANG_BIN=/path/to/oreslang ./scripts/test.sh
```

The test program exercises JSON, incremental JSON, UTF-8 rejection, duplicate-key policy, MessagePack, CBOR, Protobuf wire round-trips, and validation.

## Compiler compatibility checkpoint (2026-10-06)

This repository tracks the latest 10 compiler PRs as **unmerged proposals**, without changing its stable compiler pin or API behavior. See [docs/compiler-pr-sync.md](docs/compiler-pr-sync.md) for oreslang-serialization-and-validation-specific migration invariants, dependencies and validation gates.

## Runner CI and native-suite coverage

The `Test runner contracts` workflow checks shell syntax and uses a compiler
test double to prove repository-root execution, paths containing spaces,
explicit compiler selection, PATH fallback, exact output/exit-code propagation,
and failure when the compiler is missing. It uses read-only permissions and no
secrets. The runner now works when launched outside this repository.

This is a launcher gate, not codec conformance evidence. A 2026-10-07 probe
against compiler `5ffc52d9297d175307094d530293c69f1cafc7cd` stopped at the
unexported `Value` class imported from `src/core/value.ores`. Resolve public
exports and subsequent ownership diagnostics, then validate all codec fixtures
before selecting a supported compiler pin and enabling a native-suite CI job.


## Dynamic nested payloads and release status

JSON, MessagePack and CBOR decode unknown-schema payloads to a recursive
`Value` tree. Object fields are ordered `WireMember` entries, while
MessagePack/CBOR non-string-key maps are `MapEntry` entries; these are **not**
yet native `Map<String, Value>` materializations. Native `value_lookup` and
`value_lookup_path` allow bounded traversal across any mixture of objects,
arrays and general maps without host-language reflection.

This source design is **AOT-compatible**, but full native/AOT end-to-end
compilation, compiler-generated class/struct codecs and transitive actor-safe
sharing remain separate release gates. In particular, mutable nested
`List` fields cannot be safely shared across actor lanes until recursive
`rt share` / `rt take` / `rt copy` / `rt borrow` semantics are enforced
by the compiler. See [the ownership and AOT contract](docs/DYNAMIC-AOT-OWNERSHIP.md).

## Backend compatibility

See [the compiler compatibility contract](docs/BACKENDS.md) for pinned Java/LLVM
revisions, reproducible checks, and unsupported features.
See [the bounded Rust host reference](docs/PORTABLE_WIRE_HOST_REFERENCE.md) for the Option/Result JSON example, restricted MessagePack profile, and candidate ATB1 envelope. These are explicitly not native Atto codecs or a ratified binary ABI.
