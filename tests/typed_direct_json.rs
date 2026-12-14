//! HOST_ONLY executable reference for schema-specialized direct JSON decoding.
//! No serde_json::Value, runtime map, reflection, JIT, or Atto guest execution.
//! Field key selection is exact. The map visitor is the streaming JSON object
//! interface, not an allocated Map. A root value is returned only after EOF.
use serde::{Deserialize, Deserializer, Serialize};
use serde::de::{self, MapAccess, Visitor};
use std::fmt;

macro_rules! direct_row {
    ($name:ident, $key:ident, {$($field:ident : $ty:ty),+ $(,)?}) => {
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
                        $(let mut $field: Option<$ty> = None;)+
                        while let Some(key) = input.next_key::<$key>()? {
                            match key {
                                $($key::$field => {
                                    if $field.is_some() {
                                        return Err(de::Error::duplicate_field(stringify!($field)));
                                    }
                                    $field = Some(input.next_value::<$ty>()?);
                                }),+
                            }
                        }
                        Ok($name {
                            $($field: $field.ok_or_else(|| de::Error::missing_field(stringify!($field)))?),+
                        })
                    }
                }
                // Unlike deserialize_struct, this rejects positional arrays.
                decoder.deserialize_map(Row)
            }
        }
    };
}
direct_row!(Leaf, LeafKey, {b: i64});
direct_row!(Bar, BarKey, {m: i64, a: Leaf});
direct_row!(Foo, FooKey, {hi: i64, bar: Bar});
direct_row!(Root, RootKey, {foo: Foo});

fn decode(bytes: &[u8]) -> Result<Root, String> {
    if bytes.len() > 1_048_576 { return Err("wire payload exceeds one MiB".into()); }
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let value = Root::deserialize(&mut decoder).map_err(|e| e.to_string())?;
    decoder.end().map_err(|e| e.to_string())?;
    Ok(value)
}
const GOLDEN: &[u8] = br#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":7}}}}"#;
#[test]
fn exact_original_nested_wire_and_permutations() {
    let wanted = Root {foo: Foo {hi: 5, bar: Bar {m: 3, a: Leaf {b: 7}}}};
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
    for n in [i64::MIN, i64::MAX, 9_007_199_254_740_993, -9_007_199_254_740_993] {
        let input = format!("{}{}{}", r#"{"foo":{"hi":5,"bar":{"m":3,"a":{"b":"#, n, "}}}}");
        let value = decode(input.as_bytes()).unwrap();
        assert_eq!(value.foo.bar.a.b, n);
        assert_eq!(serde_json::to_vec(&value).unwrap(), input.as_bytes());
    }
    for end in 0..GOLDEN.len() {
        assert!(decode(&GOLDEN[..end]).is_err(), "published truncated root {end}");
    }
    let mut trailing = GOLDEN.to_vec();
    trailing.extend_from_slice(b" {}");
    assert!(decode(&trailing).is_err());
    assert!(decode(&vec![b' '; 1_048_577]).is_err());
}
