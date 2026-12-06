//! Persisted API model entities (Phase 2).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;

use crate::domain::errors::DomainError;
use crate::domain::headers::CustomHeader;
use crate::domain::multipart::FormPart;

/// Version marker for the persisted model format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelVersion {
    V1,
}

/// The persisted representation of an installed API.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiModel {
    pub name: String,
    pub base_url: String,
    pub version: ModelVersion,
    pub schema_registry: BTreeMap<String, SchemaSpec>,
    pub auth: Option<AuthConfig>,
    pub operation_groups: Vec<ApiOperationGroup>,
}

/// Bearer token source reference persisted in the model.
///
/// Only the *reference* (env var name or file path) is stored; the secret
/// itself is resolved at invocation time and never written to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum AuthConfig {
    Env { var: String },
    File { path: String },
}

impl ApiModel {
    /// Returns the registry schema for the given ref id, if present.
    pub fn schema_by_ref_id(&self, ref_id: &str) -> Option<&SchemaSpec> {
        self.schema_registry.get(ref_id)
    }
}

/// A named group of operations derived from an OpenAPI tag.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiOperationGroup {
    pub name: String,
    pub description: Option<String>,
    pub operations: Vec<ApiOperation>,
}

/// A single API operation (endpoint) exposed as a CLI command.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiOperation {
    pub name: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub method: HttpMethod,
    pub path: String,
    pub path_params: Vec<Param>,
    pub query_params: Vec<Param>,
    pub request_body: Option<BodySpec>,
    pub responses: Vec<ResponseSpec>,
}

/// A path or query parameter, keeping both the original and CLI names.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub canonical_name: String,
    pub required: bool,
    pub description: Option<String>,
    /// Value shape from the spec, captured for `--help` when present.
    pub schema: Option<SchemaSpec>,
}

/// Request body metadata; the typed schema is stored for help display only.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodySpec {
    pub required: bool,
    pub content_type: String,
    pub description: Option<String>,
    pub schema: Option<SchemaSpec>,
    /// Multipart part metadata captured at install time. `None` for every
    /// non-multipart body and for multipart bodies whose schema could not be
    /// resolved to a documented object (loose specs). Absence is compatible
    /// with model files written before this field existed.
    #[serde(default)]
    pub parts: Option<Vec<PartSpec>>,
}

/// How a multipart part is expected to be filled, derived from the spec. This
/// is display/resolution metadata only: the input syntax (`@path` versus a
/// plain value) decides how a part is framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Text,
    File,
    Object,
}

/// Captured metadata for one documented multipart part.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartSpec {
    /// Original property name from the spec (matched case-sensitively).
    pub name: String,
    /// Whether the body object lists this part in its `required` array.
    pub required: bool,
    pub kind: PartKind,
    /// Whether the property is an array (the input may repeat the part).
    pub repeated: bool,
    /// Raw `encoding.<name>.contentType` when the spec declares one.
    pub content_type: Option<String>,
}

/// An operation response body captured by status code and content type.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseSpec {
    pub status_code: String,
    pub description: Option<String>,
    /// Body content type, or `None` when the response declares no body (for
    /// example `204`).
    pub content_type: Option<String>,
    pub schema: Option<SchemaSpec>,
}

/// Composite schema kind (logical combination of schemas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(clippy::enum_variant_names)]
pub enum CompositeKind {
    AllOf,
    OneOf,
    AnyOf,
}

impl CompositeKind {
    pub fn keyword(&self) -> &'static str {
        match self {
            Self::AllOf => "allOf",
            Self::OneOf => "oneOf",
            Self::AnyOf => "anyOf",
        }
    }
}

/// A typed schema representation. Local `#/components/schemas/...` references
/// are stored as `Ref` pointing at the model's schema registry (never inlined).
/// Leaf nodes preserve their complete `raw_json` payload, while compound nodes
/// store child schemas structurally and preserve only unmodeled metadata in
/// `extra_json` to avoid duplication.
#[skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SchemaSpec {
    Ref {
        ref_id: String,
    },
    Object {
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        properties: BTreeMap<String, SchemaSpec>,
        extra_json: Option<String>,
    },
    Array {
        items: Option<Box<SchemaSpec>>,
        extra_json: Option<String>,
    },
    Primitive {
        raw_json: String,
    },
    Composite {
        composite_kind: CompositeKind,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        schemas: Vec<SchemaSpec>,
        extra_json: Option<String>,
    },
    Unknown {
        raw_json: String,
    },
}

/// HTTP method of an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Put,
    Post,
    Delete,
    Patch,
    Head,
    Options,
    Trace,
}

/// An outbound HTTP request produced by the request builder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

/// The response to an outbound HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A fully-resolved operation invocation: the selected operation plus input data.
#[derive(Debug, PartialEq, Eq)]
pub struct ApiInvocationRequest<'m> {
    pub base_url: String,
    pub operation: &'m ApiOperation,
    pub params: HashMap<String, Vec<String>>,
    pub body: Option<Vec<u8>>,
    pub auth: Option<AuthConfig>,
    pub headers: Vec<CustomHeader>,
    /// Multipart form parts with file bytes already materialized by infra.
    pub form_parts: Vec<FormPart>,
}

impl<'m> ApiInvocationRequest<'m> {
    pub fn new(
        base_url: String,
        operation: &'m ApiOperation,
        params: HashMap<String, Vec<String>>,
        body: Option<Vec<u8>>,
        auth: Option<AuthConfig>,
        headers: Vec<CustomHeader>,
        form_parts: Vec<FormPart>,
    ) -> Self {
        Self {
            base_url,
            operation,
            params,
            body,
            auth,
            headers,
            form_parts,
        }
    }
}

impl HttpMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Post => "POST",
            Self::Delete => "DELETE",
            Self::Patch => "PATCH",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
            Self::Trace => "TRACE",
        }
    }
}

/// Top-level command words owned by the CLI. Install names may not shadow
/// them (exact match), so dispatch on the first positional stays unambiguous.
pub const RESERVED_COMMAND_NAMES: &[&str] = &["api", "config"];

/// Returns the reserved command word matching `name` exactly, if any.
pub fn reserved_command_name(name: &str) -> Option<&'static str> {
    RESERVED_COMMAND_NAMES
        .iter()
        .copied()
        .find(|reserved| *reserved == name)
}

/// Validates an install name: non-empty, file/path safe, and not reserved.
///
/// Only ASCII letters, digits, `-`, and `_` are allowed, and the name must not
/// start with `-`. The narrow charset keeps the name safe as a `<name>.json`
/// file stem and as a top-level command word on every target platform.
pub fn validate_name(name: &str) -> Result<(), DomainError> {
    if name.is_empty() {
        return Err(DomainError::InvalidName {
            name: name.to_owned(),
            reason: "name must not be empty".to_owned(),
        });
    }
    // A leading '-' would make the first positional look like a flag, so the
    // installed API could never be invoked.
    if name.starts_with('-') {
        return Err(DomainError::InvalidName {
            name: name.to_owned(),
            reason: "name must not start with '-'".to_owned(),
        });
    }
    if let Some(bad) = name
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == '-' || *c == '_'))
    {
        return Err(DomainError::InvalidName {
            name: name.to_owned(),
            reason: format!(
                "name must contain only ASCII letters, digits, '-' and '_' (found {bad:?})"
            ),
        });
    }
    if reserved_command_name(name).is_some() {
        let names = RESERVED_COMMAND_NAMES
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(DomainError::InvalidName {
            name: name.to_owned(),
            reason: format!("name must not be a reserved command name: {names}"),
        });
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ordinary_names() {
        for name in ["pets", "apix", "api-2", "API", "my_api", "Pets2"] {
            assert!(validate_name(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn rejects_empty_name() {
        let err = validate_name("").unwrap_err();
        assert!(err.to_string().contains("must not be empty"), "{err}");
    }

    #[test]
    fn rejects_names_that_look_like_flags() {
        for name in ["-pets", "--pets", "-"] {
            let err = validate_name(name).unwrap_err();
            assert!(
                matches!(err, DomainError::InvalidName { .. }),
                "{name:?}: {err}"
            );
            assert!(
                err.to_string().contains("must not start with '-'"),
                "{name:?}: {err}"
            );
        }
    }

    #[test]
    fn rejects_characters_unsafe_for_files_and_commands() {
        for name in [
            "a/b",
            "a\\b",
            ".",
            "..",
            "a.b",
            "a b",
            "a\tb",
            "a\nb",
            "pets!",
            "pets:name",
            "é",
        ] {
            let err = validate_name(name).unwrap_err();
            assert!(
                matches!(err, DomainError::InvalidName { .. }),
                "{name:?}: {err}"
            );
            assert!(
                err.to_string()
                    .contains("only ASCII letters, digits, '-' and '_'"),
                "{name:?}: {err}"
            );
        }
    }

    #[test]
    fn rejects_reserved_command_names() {
        for name in ["api", "config"] {
            let err = validate_name(name).unwrap_err();
            assert!(matches!(err, DomainError::InvalidName { .. }), "{err}");
            assert!(
                err.to_string()
                    .contains("must not be a reserved command name: 'api', 'config'"),
                "{err}"
            );
        }
    }

    #[test]
    fn reserved_command_name_matches_exactly() {
        for name in RESERVED_COMMAND_NAMES {
            assert_eq!(reserved_command_name(name), Some(*name), "{name}");
        }
        for name in ["configs", "apix", "API", "Config", ""] {
            assert_eq!(reserved_command_name(name), None, "{name}");
        }
    }

    #[test]
    fn old_body_specs_without_parts_deserialize_and_omit_parts() {
        let json = r#"{"required":true,"content_type":"application/json","schema":null}"#;
        let body: BodySpec = serde_json::from_str(json).unwrap();
        assert!(body.parts.is_none());
        let serialized = serde_json::to_string(&body).unwrap();
        assert!(!serialized.contains("parts"), "{serialized}");
    }

    #[test]
    fn multipart_part_metadata_survives_a_serde_round_trip() {
        let body = BodySpec {
            required: true,
            content_type: "multipart/form-data".to_owned(),
            description: None,
            schema: None,
            parts: Some(vec![PartSpec {
                name: "photo".to_owned(),
                required: false,
                kind: PartKind::File,
                repeated: true,
                content_type: Some("image/jpeg".to_owned()),
            }]),
        };
        let serialized = serde_json::to_string(&body).unwrap();
        let round_trip: BodySpec = serde_json::from_str(&serialized).unwrap();
        assert_eq!(round_trip, body);
        assert!(serialized.contains("\"kind\":\"file\""), "{serialized}");
    }
}
