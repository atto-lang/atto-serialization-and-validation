//! HOST_ONLY executable reference for schema-specialized direct JSON decoding.
//! No serde_json::Value, runtime map, reflection, JIT, or Atto guest execution.
//! Field key selection is exact. The map visitor is the streaming JSON object
//! interface, not an allocated Map. A root value is returned only after EOF.
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

// Field names are fixed by the wire fixtures. Bind decoded values to separate local names.
macro_rules! direct_row {
    ($name:ident, $key:ident, {$($field:ident => $slot:ident : $ty:ty),+ $(,)?}) => {
        #[derive(Debug, PartialEq, Eq, Serialize)]
        struct $name { $($field: $ty),+ }
        #[allow(non_camel_case_types)]
        #[derive(Deserialize)]
        #[serde(field_identifier)]
        enum $key { $($field),+ }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
                struct Row;
                impl<'de> Visitor<'de> for Row {
                    type Value = $name;
                    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                        f.write_str(concat!("object with exact fields of ", stringify!($name)))
                    }
                    fn visit_map<M: MapAccess<'de>>(self, mut input: M) -> Result<$name, M::Error> {
                        $(let mut $slot: Option<$ty> = None;)+
                        while let Some(key) = input.next_key::<$key>()? {
                            match key {
                                $($key::$field => {
                                    if $slot.is_some() {
                                        return Err(de::Error::duplicate_field(stringify!($field)));
                                    }
                                    $slot = Some(input.next_value::<$ty>()?);
                                }),+
                            }
                        }
                        Ok($name {
                            $($field: $slot.ok_or_else(|| de::Error::missing_field(stringify!($field)))?),+
                        })
                    }
                }
                // Unlike deserialize_struct, this rejects positional arrays.
                decoder.deserialize_map(Row)
            }
        }
    };
}
direct_row!(Leaf, LeafKey, {b => b_value: i64});
direct_row!(Bar, BarKey, {m => m_value: i64, a => a_value: Leaf});
direct_row!(Foo, FooKey, {hi => hi_value: i64, bar => bar_value: Bar});
direct_row!(Root, RootKey, {foo => payload: Foo});

fn decode(bytes: &[u8]) -> Result<Root, String> {
    if bytes.len() > 1_048_576 {
        return Err("wire payload exceeds one MiB".into());
    }
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let value = Root::deserialize(&mut decoder).map_err(|e| e.to_string())?;
    decoder.end().map_err(|e| e.to_string())?;
    Ok(value)
}
const GOLDEN: &[u8] = br#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7}}}}"#;
#[test]
fn exact_original_nested_wire_and_permutations() {
    let wanted = Root {
        foo: Foo {
            hi: 5,
            bar: Bar {
                m: 3,
                a: Leaf { b: 7 },
            },
        },
    };
    for input in [
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7}}}}"#,
        r#"{"foo":{"bar":{"m":3,"a":{"b":7}},"hi":5}}"#,
        r#"{"foo":{"hi":5,"bar":{"a":{"b":7},"m":3}}}"#,
        r#"{"foo":{"bar":{"a":{"b":7},"m":3},"hi":5}}"#,
        r#"{"\u0066oo":{"h\u0069":5,"bar":{"m":3,"a":{"\u0062":7}}}}"#,
    ] {
        let decoded = decode(input.as_bytes()).unwrap();
        assert_eq!(decoded, wanted);
        assert_eq!(serde_json::to_vec(&decoded).unwrap(), GOLDEN);
    }
}
#[test]
fn every_level_rejects_missing_unknown_duplicate_or_non_object() {
    for input in [
        r#"{}"#,
        r#"{"foo":{}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7,"x":8}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7},"x":8}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7}},"x":8}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7}}},"x":8}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7,"b":8}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"m":4,"a":{"b":7}}}}"#,
        r#"{"foo":{"hi":5,"hi":6,"bar":{"m":3,"a":{"b":7}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7}}},"\u0066oo":null}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7,"\u0062":8}}}}"#,
        r#"[{"hi":5,"bar":{"m":3,"a":{"b":7}}}]"#,
        r#"{"foo":[5,{"m":3,"a":{"b":7}}]}"#,
        r#"{"foo":{"hi":5,"bar":[3,{"b":7}]}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":[7]}}}"#,
        r#"{"foo":{"hi":"5","bar":{"m":3,"a":{"b":7}}}}"#,
        r#"{"foo":{"hi":5.0,"bar":{"m":3,"a":{"b":7}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":null}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":9223372036854775808}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":-9223372036854775809}}}}"#,
        r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7,"\ud800":8}}}}"#,
    ] {
        assert!(decode(input.as_bytes()).is_err(), "admitted {input}");
    }
}
#[test]
fn exact_i64_extrema_and_no_partial_frame_publication() {
    for n in [
        i64::MIN,
        i64::MAX,
        9_007_199_254_740_993,
        -9_007_199_254_740_993,
    ] {
        let input = format!(
            "{}{}{}",
            r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":"#, n, "}}}}"
        );
        let value = decode(input.as_bytes()).unwrap();
        assert_eq!(value.foo.bar.a.b, n);
        assert_eq!(serde_json::to_vec(&value).unwrap(), input.as_bytes());
    }
    for end in 0..GOLDEN.len() {
        assert!(
            decode(&GOLDEN[..end]).is_err(),
            "published truncated root {end}"
        );
    }
    let mut trailing = GOLDEN.to_vec();
    trailing.extend_from_slice(b" {}");
    assert!(decode(&trailing).is_err());
    assert!(decode(&vec![b' '; 1_048_577]).is_err());
}

// Restricted MessagePack fixture profile: fixmap, fixstr exact names, integer
// tags. No dynamic object, map allocation, reflection or skipped unknown values.
struct Cursor<'a> {
    input: &'a [u8],
    pos: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], &'static str> {
        let end = self.pos.checked_add(n).ok_or("offset overflow")?;
        let bytes = self.input.get(self.pos..end).ok_or("truncated")?;
        self.pos = end;
        Ok(bytes)
    }
    fn byte(&mut self) -> Result<u8, &'static str> {
        Ok(self.take(1)?[0])
    }
    fn count(&mut self) -> Result<usize, &'static str> {
        let tag = self.byte()?;
        if !(0x80..=0x8f).contains(&tag) {
            return Err("expected fixmap");
        }
        Ok(usize::from(tag & 15))
    }
    fn key(&mut self) -> Result<&'a [u8], &'static str> {
        let tag = self.byte()?;
        if !(0xa0..=0xbf).contains(&tag) {
            return Err("expected fixstr");
        }
        self.take(usize::from(tag & 31))
    }
    fn integer(&mut self) -> Result<i64, &'static str> {
        Ok(match self.byte()? {
            n @ 0..=0x7f => i64::from(n),
            n @ 0xe0..=0xff => i64::from(n as i8),
            0xcc => i64::from(self.byte()?),
            0xcd => i64::from(u16::from_be_bytes(self.take(2)?.try_into().unwrap())),
            0xce => i64::from(u32::from_be_bytes(self.take(4)?.try_into().unwrap())),
            0xcf => i64::try_from(u64::from_be_bytes(self.take(8)?.try_into().unwrap()))
                .map_err(|_| "integer overflow")?,
            0xd0 => i64::from(self.byte()? as i8),
            0xd1 => i64::from(i16::from_be_bytes(self.take(2)?.try_into().unwrap())),
            0xd2 => i64::from(i32::from_be_bytes(self.take(4)?.try_into().unwrap())),
            0xd3 => i64::from_be_bytes(self.take(8)?.try_into().unwrap()),
            _ => return Err("expected integer"),
        })
    }
}
macro_rules! mp_row {
    ($fn_name:ident, $row:ident, {$($field:ident => $slot:ident : $read:ident),+}) => {
        fn $fn_name(c: &mut Cursor<'_>) -> Result<$row, &'static str> {
            $(let mut $slot = None;)+
            let n = c.count()?;
            for _ in 0..n {
                match c.key()? {
                    $(key if key == stringify!($field).as_bytes() => {
                        if $slot.is_some() { return Err("duplicate field"); }
                        $slot = Some($read(c)?);
                    }),+
                    _ => return Err("unknown field"),
                }
            }
            Ok($row { $($field: $slot.ok_or("missing field")?),+ })
        }
    };
}
fn mp_int(c: &mut Cursor<'_>) -> Result<i64, &'static str> {
    c.integer()
}
mp_row!(mp_leaf, Leaf, {b => b_value: mp_int});
mp_row!(mp_bar, Bar, {m => m_value: mp_int, a => a_value: mp_leaf});
mp_row!(mp_foo, Foo, {hi => hi_value: mp_int, bar => bar_value: mp_bar});
mp_row!(mp_root, Root, {foo => payload: mp_foo});
fn decode_mp(bytes: &[u8]) -> Result<Root, &'static str> {
    if bytes.len() > 1_048_576 {
        return Err("wire limit");
    }
    let mut c = Cursor {
        input: bytes,
        pos: 0,
    };
    let root = mp_root(&mut c)?;
    if c.pos != bytes.len() {
        return Err("trailing bytes");
    }
    Ok(root)
}
fn emit_int(n: i64, out: &mut Vec<u8>) {
    if (-32..=127).contains(&n) {
        out.push(n as u8);
    } else if n >= 0 {
        let u = n as u64;
        if u <= u8::MAX as u64 {
            out.extend([0xcc, u as u8]);
        } else if u <= u16::MAX as u64 {
            out.push(0xcd);
            out.extend((u as u16).to_be_bytes());
        } else if u <= u32::MAX as u64 {
            out.push(0xce);
            out.extend((u as u32).to_be_bytes());
        } else {
            out.push(0xcf);
            out.extend(u.to_be_bytes());
        }
    } else if n >= i8::MIN as i64 {
        out.extend([0xd0, n as u8]);
    } else if n >= i16::MIN as i64 {
        out.push(0xd1);
        out.extend((n as i16).to_be_bytes());
    } else if n >= i32::MIN as i64 {
        out.push(0xd2);
        out.extend((n as i32).to_be_bytes());
    } else {
        out.push(0xd3);
        out.extend(n.to_be_bytes());
    }
}
fn encode_mp(root: &Root) -> Vec<u8> {
    let mut out = b"\x81\xa3foo\x82\xa2hi".to_vec();
    emit_int(root.foo.hi, &mut out);
    out.extend(b"\xa3bar\x82\xa1m");
    emit_int(root.foo.bar.m, &mut out);
    out.extend(b"\xa1a\x81\xa1b");
    emit_int(root.foo.bar.a.b, &mut out);
    out
}
fn unhex(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    assert!(s
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
#[test]
fn shared_nested_cross_format_corpus() {
    // The dynamic Value is ONLY the test manifest, never decoded payload.
    let catalog: serde_json::Value = serde_json::from_str(include_str!(
        "../fixtures/serde/nested-direct-codec-v1.json"
    ))
    .unwrap();
    assert_eq!(catalog["contract"], "nested-direct-codec-v1");
    assert_eq!(catalog["status"], "CANDIDATE_GUEST_NOT_EXECUTED");
    let mut counts = [0; 4];
    let mut ids = std::collections::BTreeSet::new();
    for row in catalog["cases"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        assert!(ids.insert(id));
        let bytes = unhex(row["input_hex"].as_str().unwrap());
        let (is_json, result) = match row["codec"].as_str().unwrap() {
            "json" => (true, decode(&bytes)),
            "messagepack" => (false, decode_mp(&bytes).map_err(str::to_owned)),
            _ => panic!("unknown codec"),
        };
        match row["expected"].as_str().unwrap() {
            "accept" => {
                let root = result.unwrap_or_else(|e| panic!("{id}: {e}"));
                let actual = if is_json {
                    serde_json::to_vec(&root).unwrap()
                } else {
                    encode_mp(&root)
                };
                assert_eq!(
                    actual,
                    unhex(row["canonical_hex"].as_str().unwrap()),
                    "{id}"
                );
                let binary = encode_mp(&root);
                assert_eq!(decode_mp(&binary).unwrap(), root);
                assert_eq!(decode(&serde_json::to_vec(&root).unwrap()).unwrap(), root);
                counts[if is_json { 0 } else { 2 }] += 1;
            }
            "reject" => {
                assert!(result.is_err(), "{id}");
                assert!(row.get("canonical_hex").is_none());
                counts[if is_json { 1 } else { 3 }] += 1;
            }
            _ => panic!("unknown expected decision"),
        }
    }
    assert_eq!(counts, [4, 6, 4, 6]);
}
#[test]
fn messagepack_integer_boundaries_and_truncation() {
    for n in [
        i64::MIN,
        i32::MIN as i64 - 1,
        i32::MIN as i64,
        -32769,
        -32768,
        -129,
        -128,
        -33,
        -32,
        -1,
        0,
        127,
        128,
        255,
        256,
        65535,
        65536,
        u32::MAX as i64,
        u32::MAX as i64 + 1,
        i64::MAX,
    ] {
        let mut out = Vec::new();
        emit_int(n, &mut out);
        let mut c = Cursor {
            input: &out,
            pos: 0,
        };
        assert_eq!(c.integer().unwrap(), n);
        assert_eq!(c.pos, out.len());
        for k in 0..out.len() {
            assert!(Cursor {
                input: &out[..k],
                pos: 0
            }
            .integer()
            .is_err());
        }
    }
    let root = decode(GOLDEN).unwrap();
    let bytes = encode_mp(&root);
    for k in 0..bytes.len() {
        assert!(decode_mp(&bytes[..k]).is_err());
    }
}
