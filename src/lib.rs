#![forbid(unsafe_code)]
// A Party's Stream is read here, so no count or index taken from it wraps or
// panics; the tests' own made-up input is left to them.
#![cfg_attr(
    not(test),
    warn(clippy::arithmetic_side_effects, clippy::indexing_slicing)
)]

//! The TOON content contract — a technology of `xmip-core-contract`.
//!
//! Two claims (ADR-0042): **well-formedness is a given** — every Stream is
//! read as Token-Oriented Object Notation and a failure names its line and
//! column — and **conformance is a given once the contract is named** — a
//! Receive or Send Location that refers to this contract with a JSON Schema
//! bound has every Stream held to it. TOON is a notation for the JSON data
//! model, so the schema is the one the `json-schema` contract reads, and that
//! sibling evaluates it against the value [`toon`] parses; this crate owns the
//! notation and nothing of the schema language (ADR-0044).
//!
//! **Built with its `declaration` feature alone** the crate is
//! [`declaration`].

#[cfg(feature = "declaration")]
pub mod declaration;

#[cfg(feature = "default")]
mod header;
#[cfg(feature = "default")]
mod token;
#[cfg(feature = "default")]
pub mod toon;

#[cfg(feature = "default")]
use contract::{
    Contract, ContractDescriptor, ContractError, ContractFactory, ContractId, ValidationIssue,
    ValidationResult,
};
#[cfg(feature = "default")]
use contract_json_schema::schema::Schema;
#[cfg(feature = "default")]
use serde_json::Value;
#[cfg(feature = "default")]
use stream::BaseStream;
#[cfg(feature = "default")]
use xcore::settings::Settings;

#[cfg(feature = "default")]
pub use toon::{Malformed, parse};

#[cfg(feature = "default")]
const REPRESENTATION: &str = codec::mime::TOON;

/// The TOON contract, bare or bound to a JSON Schema.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct Toon {
    descriptor: ContractDescriptor,
    schema: Option<Schema>,
}

#[cfg(feature = "default")]
impl Toon {
    /// Well-formedness only.
    #[must_use]
    pub fn new() -> Self {
        Self {
            descriptor: descriptor("toon".to_string()),
            schema: None,
        }
    }

    /// Well-formedness and conformance to `schema`, compiled here, once, by
    /// the `json-schema` contract.
    ///
    /// # Errors
    /// The schema must itself be a JSON Schema: an object or a boolean, whose
    /// references end (`Schema::compile`).
    pub fn with_schema(schema: &Value) -> Result<Self, ContractError> {
        let schema = Schema::compile(schema)?;
        Ok(Self {
            descriptor: descriptor(format!("toon:{}", schema.name())),
            schema: Some(schema),
        })
    }

    /// Whether a schema is bound.
    #[must_use]
    pub const fn is_bound(&self) -> bool {
        self.schema.is_some()
    }
}

#[cfg(feature = "default")]
impl Default for Toon {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "default")]
fn descriptor(id: String) -> ContractDescriptor {
    ContractDescriptor {
        id: ContractId(id),
        version: "1".to_string(),
        representation: REPRESENTATION.to_string(),
    }
}

#[cfg(feature = "default")]
impl Contract for Toon {
    fn descriptor(&self) -> &ContractDescriptor {
        &self.descriptor
    }

    fn identify(&self, stream: &BaseStream) -> Result<bool, ContractError> {
        if let Some(media_type) = stream.media_type() {
            return Ok(is_toon_media_type(media_type));
        }
        Ok(contract::text(stream)?.is_ok_and(looks_like_toon))
    }

    fn validate(&self, stream: &BaseStream) -> Result<ValidationResult, ContractError> {
        let text = contract::text(stream)?
            .map_err(|error| ContractError::new(format!("not UTF-8 text: {error}")))?;
        let instance = match parse(text) {
            Ok(instance) => instance,
            Err(malformed) => {
                return Ok(ValidationResult::of(vec![ValidationIssue::at(
                    "malformed",
                    format!("not valid TOON: {}", malformed.message),
                    format!("line {} column {}", malformed.line, malformed.column),
                )]));
            }
        };
        let issues = match &self.schema {
            Some(bound) => bound.check(&instance, text.len()),
            None => Vec::new(),
        };
        Ok(ValidationResult::of(issues))
    }
}

#[cfg(feature = "default")]
fn is_toon_media_type(media_type: &str) -> bool {
    let essence = contract::media::essence(media_type);
    essence.eq_ignore_ascii_case(codec::mime::TOON)
        || essence.eq_ignore_ascii_case("text/toon")
        || essence.ends_with("+toon")
}

/// The first non-blank line is an array header, `key[N]...:` or `[N]...:`,
/// which nothing else writes. A plain `key: value` document is YAML's shape
/// as much as TOON's and is not claimed by sniffing.
#[cfg(feature = "default")]
fn looks_like_toon(text: &str) -> bool {
    let Some(line) = text.lines().map(str::trim).find(|line| !line.is_empty()) else {
        return false;
    };
    let Some((count, after)) = line
        .split_once('[')
        .and_then(|(_, header)| header.split_once(']'))
    else {
        return false;
    };
    let count = count.trim_start_matches('#');
    let count = count.trim_end_matches(['\t', '|']);
    if count.is_empty() || !count.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let after = after
        .strip_prefix('{')
        .and_then(|fields| fields.split_once('}'))
        .map_or(after, |(_, rest)| rest);
    after.starts_with(':')
}

/// Loads the contract a Location names: `toon` or an empty reference is the
/// bare contract, anything else is the path of a JSON Schema file.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct ToonFactory;

#[cfg(feature = "default")]
impl ContractFactory for ToonFactory {
    fn technology(&self) -> &'static str {
        declaration::NAME
    }

    fn settings(&self) -> &'static Settings {
        declaration::SETTINGS
    }

    fn load(&self, reference: &str) -> Result<Box<dyn Contract>, ContractError> {
        let reference = reference.trim();
        if reference.is_empty() || reference == self.technology() {
            return Ok(Box::new(Toon::new()));
        }
        let bytes = std::fs::read(reference).map_err(|error| {
            ContractError::new(format!("cannot read schema {reference}: {error}"))
        })?;
        let schema = contract::document::json(&bytes).map_err(|error| {
            ContractError::new(format!("schema {reference} is not valid JSON: {error}"))
        })?;
        Ok(Box::new(Toon::with_schema(&schema)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::fixture::stream_as as stream;
    use serde_json::json;
    use stream::XmipStream;
    use xcore::XmipStreamId;

    fn order_schema() -> Value {
        json!({
            "$id": "order",
            "type": "object",
            "required": ["id", "lines"],
            "properties": {
                "id": { "type": "string", "minLength": 1 },
                "lines": {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "type": "object",
                        "required": ["sku", "qty"],
                        "properties": {
                            "sku": { "type": "string" },
                            "qty": { "type": "integer", "minimum": 1 }
                        }
                    }
                }
            },
            "additionalProperties": false
        })
    }

    const ORDER: &str = "id: A1\nlines[2]{sku,qty}:\n  X,2\n  Y,1";

    #[test]
    fn the_bare_contract_holds_well_formed_toon_and_names_where_it_breaks() {
        let bare = Toon::new();
        assert!(!bare.is_bound());
        assert_eq!(bare.descriptor().id.0, "toon");
        let held = bare
            .validate(&stream(ORDER, None))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
        let ragged = bare
            .validate(&stream("lines[2]{sku,qty}:\n  X,2\n  Y", None))
            .expect("the Stream should be judged");
        assert!(!ragged.valid);
        assert_eq!(ragged.issues[0].code, "malformed");
        assert_eq!(ragged.issues[0].path.as_deref(), Some("line 3 column 3"));
        assert!(ragged.issues[0].message.contains("the row has 1 values"));
        let bytes = XmipStream::new(XmipStreamId::new(2), vec![0xff, 0xfe], None);
        assert!(
            bare.validate(&bytes).is_err(),
            "not text is an error, not an issue"
        );
    }

    #[test]
    fn the_bound_contract_holds_a_conforming_order_and_names_every_departure() {
        let bound = Toon::with_schema(&order_schema()).expect("the schema should compile");
        assert!(bound.is_bound());
        assert_eq!(bound.descriptor().id.0, "toon:order");
        let held = bound
            .validate(&stream(ORDER, None))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
        let departed = bound
            .validate(&stream(
                "id: \"\"\nlines[1]{sku,qty}:\n  1,0\nextra: true",
                None,
            ))
            .expect("the Stream should be judged");
        assert!(!departed.valid);
        let paths: Vec<&str> = departed
            .issues
            .iter()
            .filter_map(|issue| issue.path.as_deref())
            .collect();
        assert!(paths.contains(&"/id"), "{paths:?}");
        assert!(paths.contains(&"/lines/0/sku"), "{paths:?}");
        assert!(paths.contains(&"/lines/0/qty"), "{paths:?}");
        assert!(paths.contains(&"/extra"), "{paths:?}");
        assert!(Toon::with_schema(&json!("no")).is_err());
    }

    #[test]
    fn identifies_by_media_type_or_by_an_array_header() {
        let bare = Toon::new();
        let is = |text: &str, media: Option<&str>| {
            bare.identify(&stream(text, media))
                .expect("the Stream should be looked at")
        };
        assert!(is("x", Some(codec::mime::TOON)));
        assert!(is("x", Some("text/toon; charset=utf-8")));
        assert!(!is("a[1]: b", Some(codec::mime::YAML)));
        assert!(is("tags[3]: a,b,c", None));
        assert!(is("  items[#2|]{id|name}:", None));
        assert!(is("[2]: 1,2", None));
        assert!(!is("name: a", None));
        assert!(!is("a[b]: c", None));
        assert!(!is("[1, 2]", None));
        assert!(!is("", None));
    }

    #[test]
    fn the_factory_loads_bare_and_bound() {
        let factory = ToonFactory;
        assert_eq!(factory.technology(), "toon");
        assert_eq!(
            factory
                .load("")
                .expect("an empty reference should load the bare contract")
                .descriptor()
                .id
                .0,
            "toon"
        );
        assert_eq!(
            factory
                .load("toon")
                .expect("the technology's name should load the bare contract")
                .descriptor()
                .id
                .0,
            "toon"
        );
        let dir = file::temporary::Folder::new("contract-toon");
        let file = dir.join("order.schema.json");
        std::fs::write(&file, order_schema().to_string())
            .expect("the schema file should be written");
        let bound = factory
            .load(file.to_str().expect("the temporary path should be UTF-8"))
            .expect("the reference should open the bound contract");
        assert_eq!(bound.descriptor().id.0, "toon:order");
        let held = bound
            .validate(&stream(ORDER, None))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
        assert!(
            factory
                .load(
                    dir.join("missing.json")
                        .to_str()
                        .expect("the temporary path should be UTF-8")
                )
                .is_err()
        );
    }

    #[test]
    fn toon_declares_its_settings_and_reads_through_them() {
        use declaration::SETTINGS;
        use xcore::settings::{Applies, given};
        SETTINGS.assert_sound();
        assert!(ToonFactory.open(Applies::Both, &[]).is_ok(), "bare");
        let unread = ToonFactory
            .open(
                Applies::Receive,
                &[given("reference", "/no/such/order.json")],
            )
            .err()
            .expect("an unread file should be refused");
        assert!(
            unread.message.contains("/no/such/order.json"),
            "{}",
            unread.message
        );
        let refused = ToonFactory
            .open(Applies::Send, &[given("unheard_of", "x")])
            .err()
            .expect("an unknown setting should be refused");
        assert!(
            refused.message.contains("unheard_of"),
            "{}",
            refused.message
        );
    }
}
