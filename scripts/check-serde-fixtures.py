#!/usr/bin/env python3
"""Source-only serde vector drift check; NEVER reports native guest PASS."""
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "fixtures/serde/adversarial-v1.json"
SUITES = {"json": "tests/json_test.ores", "messagepack": "tests/messagepack_test.ores"}


def strip_comments(source: str) -> str:
    """Remove Oreslang // and /* */ comments without altering string literals.

    Preserve whitespace and line breaks so adjacent tokens cannot merge.
    A dangling block comment makes the source-only audit fail closed.
    """
    out = []
    index = 0
    mode = "code"
    quote = ""
    escaped = False
    while index < len(source):
        char = source[index]
        pair = source[index:index + 2]
        if mode == "code":
            if pair == "//":
                mode = "line_comment"
                out.extend((" ", " "))
                index += 2
                continue
            if pair == "/*":
                mode = "block_comment"
                out.extend((" ", " "))
                index += 2
                continue
            if char in ("'", '"'):
                mode = "string"
                quote = char
                escaped = False
            out.append(char)
        elif mode == "string":
            out.append(char)
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == quote:
                mode = "code"
        elif mode == "line_comment":
            out.append("\n" if char == "\n" else " ")
            if char == "\n":
                mode = "code"
        elif mode == "block_comment":
            if pair == "*/":
                out.extend((" ", " "))
                index += 2
                mode = "code"
                continue
            out.append("\n" if char == "\n" else " ")
        index += 1

    if mode == "block_comment":
        raise ValueError("unterminated guest source block comment")
    return "".join(out)


def check() -> None:
    raw = MANIFEST.read_bytes()
    data = json.loads(raw)
    if data.get("schema") != "attolang.serde.adversarial-v1":
        raise ValueError("unsupported fixture manifest schema")
    if data.get("source_suites") != SUITES:
        raise ValueError("guest suite paths drifted")
    main = strip_comments((ROOT / data["guest_entrypoint"]).read_text())
    for symbol in ("run_json_tests", "run_messagepack_tests"):
        if not re.search(r"(?m)^\s*imports::" + symbol + r"\s*\(\s*\)\s*;", main):
            raise ValueError(f"{symbol} is not invoked by guest entrypoint")

    cases = data["cases"]
    if len(cases) != 21:
        raise ValueError(f"expected 21 exact guest vectors, got {len(cases)}")
    seen = set()
    counts = {"Err": 0, "Ok": 0}
    sources = {fmt: strip_comments((ROOT / path).read_text()) for fmt, path in SUITES.items()}

    for case in cases:
        case_id = case["id"]
        fmt, symbol, expected = case["format"], case["guest_symbol"], case["expected_result"]
        if case_id in seen or case_id != f"{fmt}.{symbol}" or fmt not in SUITES:
            raise ValueError(f"duplicate/invalid case id: {case_id}")
        seen.add(case_id)
        if expected not in counts:
            raise ValueError(f"invalid Result expectation: {case_id}")
        counts[expected] += 1
        if expected == "Err" and not case.get("expected_error_code"):
            raise ValueError(f"error code not specified: {case_id}")
        if expected == "Ok" and "expected_error_code" in case:
            raise ValueError(f"Ok case declares error code: {case_id}")

        hex_bytes = case["bytes_hex"]
        if not re.fullmatch(r"(?:[0-9a-f]{2})+", hex_bytes):
            raise ValueError(f"invalid canonical bytes: {case_id}")
        source = sources[fmt]
        fixture = re.search(
            r"\bval\s+Result<DecodedValue,\s*DecodeError>\s+"
            + re.escape(symbol)
            + r"\s*=\s*imports::decode(?:_default)?\s*\(\s*new List<int>\s*\(([^)]*)\)",
            source,
            re.S,
        )
        if not fixture:
            raise ValueError(f"guest fixture missing: {case_id}")
        literals = fixture.group(1)
        if not re.fullmatch(r"\s*\d+(?:\s*,\s*\d+)*\s*", literals):
            raise ValueError(f"nonliteral guest fixture bytes: {case_id}")
        actual = bytes(int(part.strip()) for part in literals.split(","))
        if actual.hex() != hex_bytes:
            raise ValueError(f"manifest/guest bytes mismatch: {case_id}")
        predicate = r"\bimports::require_true\s*\(\s*" + ("!" if expected == "Ok" else "")
        predicate += re.escape(symbol) + r"\.is_err\s*\(\s*\)"
        if not re.search(predicate, source, re.S):
            raise ValueError(f"guest Result assertion missing: {case_id}")

    # Verify that every negative vector's typed error classification is
    # independently asserted by guest source, not merely listed in JSON.
    diagnostic_symbols = {
        "trailing_comma": "trailing_comma_detail",
        "leading_zero": "leading_zero_detail",
        "truncated_exponent": "incomplete_exponent_detail",
        "invalid_literal_case": "invalid_literal_detail",
        "lone_high_surrogate": "lone_surrogate_detail",
        "invalid_escape": "invalid_escape_detail",
        "trailing_second_value": "trailing_second_value_detail",
    }
    json_source = sources["json"]
    for case in cases:
        if case["format"] != "json" or case["expected_result"] != "Err":
            continue
        symbol = diagnostic_symbols.get(case["guest_symbol"])
        if symbol is None:
            raise ValueError(f"missing JSON diagnostics mapping: {case['id']}")
        match = re.search(
            r"\bval\s+DecodeAttempt\s+" + re.escape(symbol)
            + r"\s*=\s*imports::decode_attempt\s*\(\s*new List<int>\s*\(([^)]*)\)",
            json_source, re.S,
        )
        if not match:
            raise ValueError(f"JSON guest typed assertion missing: {case['id']}")
        source_bytes = bytes(int(part.strip()) for part in match.group(1).split(","))
        if source_bytes.hex() != case["bytes_hex"]:
            raise ValueError(f"JSON diagnostic bytes mismatch: {case['id']}")
        expected_status = 1 if case["guest_symbol"] == "truncated_exponent" else 2
        if not re.search(
            r"\bimports::require_int\s*\(\s*" + re.escape(symbol)
            + r"\.status\s*,\s*" + str(expected_status) + r"\s*,",
            json_source,
        ):
            raise ValueError(f"JSON guest DecodeAttempt status missing: {case['id']}")
        if not re.search(
            r"\b" + re.escape(symbol)
            + r"\.error\.code\s*==\s*"
            + re.escape(json.dumps(case["expected_error_code"])),
            json_source,
        ):
            raise ValueError(f"JSON guest error code mismatch: {case['id']}")

    mp_source = sources["messagepack"]
    diagnostics = {}
    for match in re.finditer(
        r"\brequire_messagepack_error\s*\(\s*new List<int>\s*\(([^)]*)\)\s*,\s*\"([a-z0-9_]+)\"\s*\)",
        mp_source, re.S,
    ):
        encoded = bytes(int(part.strip()) for part in match.group(1).split(",")).hex()
        if encoded in diagnostics:
            raise ValueError(f"duplicate MessagePack diagnostic vector: {encoded}")
        diagnostics[encoded] = match.group(2)
    negatives = [x for x in cases if x["format"] == "messagepack" and x["expected_result"] == "Err"]
    if len(diagnostics) != len(negatives):
        raise ValueError("MessagePack guest typed diagnostics count drift")
    for case in negatives:
        if diagnostics.get(case["bytes_hex"]) != case["expected_error_code"]:
            raise ValueError(f"MessagePack guest error classification drift: {case['id']}")

    # An Ok without the right decoded data is not a positive-control pass.
    positive_controls = {
        "messagepack.array16_exact": {
            "value": {"kind": "array", "integer_elements": [1, 2]},
            "assertions": [
                ("array16_decoded.value.array_value.length", 2),
                ("array16_decoded.value.array_value[0].kind", 2),
                ("array16_decoded.value.array_value[0].number_lexeme[0]", 49),
                ("array16_decoded.value.array_value[1].kind", 2),
                ("array16_decoded.value.array_value[1].number_lexeme[0]", 50),
            ],
        },
        "messagepack.map16_exact": {
            "value": {"kind": "map", "integer_pairs": [[1, 2]]},
            "assertions": [
                ("map16_decoded.value.kind", 8),
                ("map16_decoded.value.map_value.length", 1),
                ("map16_decoded.value.map_value[0].key.kind", 2),
                ("map16_decoded.value.map_value[0].key.number_lexeme[0]", 49),
                ("map16_decoded.value.map_value[0].value.kind", 2),
                ("map16_decoded.value.map_value[0].value.number_lexeme[0]", 50),
            ],
        },
    }
    seen_positive = set()
    for case in cases:
        if case["expected_result"] == "Err":
            if "expected_decoded" in case:
                raise ValueError(f"Err must not have decoded-value expectation: {case['id']}")
            continue
        item = positive_controls.get(case["id"])
        if item is None or case.get("expected_decoded") != item["value"]:
            raise ValueError(f"missing/incorrect positive value fixture: {case['id']}")
        seen_positive.add(case["id"])
        source = sources[case["format"]]
        for expression, number in item["assertions"]:
            predicate = (
                r"\bimports::require_int\s*\(\s*" + re.escape(expression)
                + r"\s*,\s*" + str(number) + r"\s*,"
            )
            if not re.search(predicate, source, re.S):
                raise ValueError(f"positive guest value assertion missing: {case['id']} {expression}")
    if seen_positive != set(positive_controls):
        raise ValueError("positive control coverage drift")

    if counts != {"Err": 19, "Ok": 2}:
        raise ValueError(f"wrong negative/positive coverage: {counts}")
    print("SOURCE_ONLY fixture audit: PASS (21 vectors; 19 typed Err diagnostics; 2 value-checked Ok controls)")
    print("fixture_manifest_sha256=" + hashlib.sha256(raw).hexdigest())
    print("NATIVE_GUEST_EVIDENCE=NOT_EXECUTED")


if __name__ == "__main__":
    try:
        check()
    except (OSError, KeyError, TypeError, ValueError) as exc:
        print("SOURCE_ONLY fixture audit: FAIL: " + str(exc), file=sys.stderr)
        sys.exit(1)
