# Refined string / Zorde layering integration gate (candidate)

This patch is a dynamic validation repair, not compiler construction or guest qualification.

The existing refined-string facade already implements ASCII letters (policy 1), uppercase/lowercase ASCII (2/3), and a pinned Han policy (6). Preserve policy IDs. Unicode uppercase/lowercase (4/5) remain reserved, and validation denies them. Do not substitute host locale tables.

The shared scalar byte limit of 65,536 is a dynamic admission/work policy, not the meaning of a type's Unicode length. The exact-limit test allows a wide scalar interval to distinguish the work cap from a semantic constraint. The common UTF-8 scanner rejects malformed sequences; no Unicode normalization is implied.

AttoSpec's type-declarations-v1 distinguishes `define type Z as ...`, `declare type Z = ...`, and the later `denote type Z = ...` target. Do not interpret the website's historical `define type Z = ...` preview as normative or silently accept an unresolved declaration. The type owner must settle the refinement-bearing grammar and generated alias constructor policy before publication. Opaque newtypes retain nominal identity; a transparent refined alias must retain its predicate but must not be promoted to a nominal type.

Next integration gates:
- core: borrowed bytes, closed scalar and character predicates, fixed error codes; no list snapshots, dynamic report creation, host services or implicit allocation.
- alloc: owned descriptor/snapshot, dynamic Value and reports; explicit allocator provider, stable ownership and no unchecked mutation.
- std: hosted codecs and stream adapters; format-only pure codecs may live below std when their requirements permit.
- compiler: one normalized descriptor and checked construction; validated raw dynamic Value/report is never a trusted typed witness. Reject unsupported constraints before emitting executable code.
- conformance: exact guest positives and negatives, including malformed UTF-8, ASCII policy, length bounds, allocation behavior, alias mutation, cast and decoder bypass.

Related scalar budget PR #42 touches scalar_core and the scalar facade; this patch uses the existing mainline limit and changes the separate refined_string path. Legacy #40 is the overlapping scalar-budget work, not a replacement for this path. This document and the unique #102 scanner/diagnostic changes are now integrated on #101; do not merge #102 separately. Shared scalar primitives are staged at atto-common-source#208, pending native qualification. Protected main remains unchanged.

Status: source implementation and staged guest regressions; native compiler/guest execution NOT_EXECUTED.

## Shared transition integration candidate

The two scalar-only files in `src/core/unicode_transition.ores` and `src/core/zorde_string_policy.ores` are compatibility projections of atto-common-source#208 at commit 6cf0cae17284fe99432dd1ec50c53eeebb79090b. The only transformation is function return spelling `)->` (with spaces in source) to the existing legacy `):` form; the Rust projection test reverses it and verifies the original Git blob IDs (d05e83b6ae736c974f8aae63a17b60f2630c7133, 617dff5d4b494942bd396e53805eff0acd86a7f4). These are temporary pinned projections, not independent semantics or a new backend selector. Switch to direct canonical library imports once exact guest qualification supports them.

All scalar counting and public prefix admission now use the same transition; the dynamic ASCII path scans once and preserves malformed/length/policy precedence. Han retains its pinned table and second scalar decode pass over stable input. Direct prefix admission rejects invalid lead bytes and inconsistent widths, including incomplete malformed prefixes. No physical allocation or compiled guest guarantee.
