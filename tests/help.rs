//! End-to-end discovery tests (Phase 4 + issue #5): `--help` at the API,
//! group, and command levels renders spec-derived descriptions, parameter
//! value shapes, request bodies, and response schemas without sending a request.

mod common;

use common::{install, run_cli, temp_dir};

#[test]
fn api_help_lists_groups_with_descriptions() {
    let dir = temp_dir("help-api");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Commands for API 'pets'"), "{stdout}");
    assert!(stdout.contains("pets"), "{stdout}");
    assert!(stdout.contains("store"), "{stdout}");
    assert!(stdout.contains("default"), "{stdout}");
    assert!(stdout.contains("Everything about your pets"), "{stdout}");
    assert!(stdout.contains("Access to store orders"), "{stdout}");
}

#[test]
fn group_help_lists_commands_with_summaries() {
    let dir = temp_dir("help-group");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "pets", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("get-pets"), "{stdout}");
    assert!(stdout.contains("List pets"), "{stdout}");
    assert!(stdout.contains("create-pet"), "{stdout}");
    assert!(stdout.contains("get-pet"), "{stdout}");
    assert!(stdout.contains("Get a pet by id"), "{stdout}");
    assert!(stdout.contains("get-binary"), "{stdout}");
}

#[test]
fn untagged_operation_appears_in_default_group_help() {
    let dir = temp_dir("help-default");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "default", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("get-ping"), "{stdout}");
    assert!(stdout.contains("Health check"), "{stdout}");
}

#[test]
fn command_help_shows_summary_request_line_and_parameter_shapes() {
    let dir = temp_dir("help-command");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "pets", "get-pets", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let summary = stdout.find("List pets").expect("summary is rendered");
    let description = stdout
        .find("Returns all pets, optionally filtered")
        .expect("description is rendered");
    let request_line = stdout
        .find("Request: GET /pets")
        .expect("request line is rendered");
    assert!(
        summary < description && description < request_line,
        "description should follow the summary and precede after-long-help: {stdout}"
    );
    assert!(stdout.contains("--status"), "{stdout}");
    assert!(stdout.contains("Filter by status"), "{stdout}");
    assert!(stdout.contains("(optional)"), "{stdout}");
    assert!(
        stdout.contains(
            r#"type: string; enum: "available", "pending", "sold"; example: "available""#
        ),
        "{stdout}"
    );
    assert!(stdout.contains("--tag"), "{stdout}");
    assert!(stdout.contains("type: array<string>"), "{stdout}");
}

#[test]
fn command_help_shows_body_walkthrough_with_required_fields() {
    let dir = temp_dir("help-body");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "pets", "create-pet", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Request body"), "{stdout}");
    assert!(stdout.contains("application/json (required)"), "{stdout}");
    assert!(stdout.contains("Pet (object) {"), "{stdout}");
    assert!(
        stdout.contains("id: integer (required) (minimum: 1) — Pet id"),
        "{stdout}"
    );
    assert!(
        stdout.contains("name: string (required) (minLength: 1) — Pet name"),
        "{stdout}"
    );
    assert!(
        stdout.contains(r#"status: string (enum: "available", "pending", "sold"; example: "available") — Pet status in the store"#),
        "{stdout}"
    );
    assert!(stdout.contains("owner: Owner (object) {"), "{stdout}");
    assert!(
        stdout.contains("name: string (required) — Owner display name"),
        "{stdout}"
    );
    assert!(!stdout.contains("$ref"), "{stdout}");
}

#[test]
fn command_help_shows_required_marker_and_description() {
    let dir = temp_dir("help-required");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "pets", "get-pet", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("--pet-id"), "{stdout}");
    assert!(stdout.contains("Numeric id of the pet"), "{stdout}");
    assert!(stdout.contains("(required)"), "{stdout}");
    assert!(
        stdout.contains("type: integer; minimum: 1; example: 42"),
        "{stdout}"
    );
}

#[test]
fn command_help_shows_resolved_reference_schema_and_responses() {
    let dir = temp_dir("help-ref");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "store", "place-order", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Request: POST /store/orders"), "{stdout}");
    assert!(stdout.contains("Order (object) {"), "{stdout}");
    assert!(
        stdout.contains("id: integer (required) (minimum: 1) — Order id"),
        "{stdout}"
    );
    assert!(
        stdout.contains("quantity: integer (minimum: 1; default: 1) — Number of units"),
        "{stdout}"
    );
    assert!(stdout.contains("Responses"), "{stdout}");
    assert!(
        stdout.contains("200 application/json — The placed order"),
        "{stdout}"
    );
    assert!(
        stdout.contains("404 application/json — Pet not found"),
        "{stdout}"
    );
    assert!(stdout.contains("Error (object) {"), "{stdout}");
    assert!(
        stdout.contains("message: string (required) — Human-readable error message"),
        "{stdout}"
    );
    assert!(!stdout.contains("$ref"), "{stdout}");
}

#[test]
fn command_help_renders_array_response_schemas() {
    let dir = temp_dir("help-array-response");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "pets", "get-pets", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("200 application/json — A list of pets"),
        "{stdout}"
    );
    assert!(stdout.contains("array<Pet> ["), "{stdout}");
    assert!(stdout.contains("Pet (object) {"), "{stdout}");
    assert!(!stdout.contains("items:"), "{stdout}");
    assert!(stdout.contains("tags: array<string>"), "{stdout}");
    assert!(stdout.contains("owner: Owner (object) {"), "{stdout}");
    assert!(
        stdout.contains("400 application/json — Invalid filter"),
        "{stdout}"
    );
    assert!(!stdout.contains("$ref"), "{stdout}");
}

#[test]
fn command_help_lists_contentless_response_status_codes() {
    let dir = temp_dir("help-no-content");
    install(&dir, "pets", None);

    let out = run_cli(&dir, &["pets", "default", "get-ping", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Responses"), "{stdout}");
    assert!(stdout.contains("204 — Healthy"), "{stdout}");
    assert!(!stdout.contains("schema not documented"), "{stdout}");
}

#[test]
fn command_help_documents_custom_headers_without_sending() {
    let dir = temp_dir("help-headers");
    // Port 1 is not serving HTTP; a request attempt would fail and exit 1.
    install(&dir, "pets", Some("http://127.0.0.1:1"));

    let out = run_cli(&dir, &["pets", "pets", "get-pet", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("-H, --clining-header <HEADER>"), "{stdout}");
    assert!(
        stdout.contains("Custom header as 'Name: value'"),
        "{stdout}"
    );
}

#[test]
fn command_help_does_not_send_a_request() {
    let dir = temp_dir("help-read-only");
    // Port 1 is not serving HTTP; a request attempt would fail and exit 1.
    install(&dir, "pets", Some("http://127.0.0.1:1"));

    let out = run_cli(&dir, &["pets", "store", "place-order", "--help"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Request: POST /store/orders"), "{stdout}");
}

#[test]
fn command_help_terminates_for_mutually_recursive_schemas() {
    // Regression test for the Bamboo hang: densely mutually recursive
    // response schemas (every component reaches every other, directly or
    // through a list wrapper) used to unfold into one subtree per distinct
    // path through the graph, so building the command tree never finished.
    let dir = temp_dir("help-cyclic");
    let specs = dir.join("specs");
    std::fs::create_dir_all(&specs).unwrap();
    let spec_path = specs.join("cyclic.json");
    std::fs::write(
        &spec_path,
        r##"{
            "openapi": "3.0.0",
            "info": { "title": "Cyclic", "version": "1.0.0" },
            "servers": [{ "url": "https://api.example.com/v1" }],
            "paths": {
                "/agents/{agentId}": {
                    "get": {
                        "operationId": "getAgentInformation",
                        "parameters": [
                            { "name": "agentId", "in": "path", "required": true, "schema": { "type": "integer" } }
                        ],
                        "responses": {
                            "200": {
                                "description": "Agent details",
                                "content": {
                                    "application/json": { "schema": { "$ref": "#/components/schemas/AgentInfo" } }
                                }
                            }
                        }
                    }
                }
            },
            "components": {
                "schemas": {
                    "AgentInfo": {
                        "type": "object",
                        "properties": {
                            "jobs": { "$ref": "#/components/schemas/JobList" },
                            "moreJobs": { "$ref": "#/components/schemas/JobList" },
                            "plan": { "$ref": "#/components/schemas/Plan" }
                        }
                    },
                    "JobList": {
                        "type": "object",
                        "properties": {
                            "all": { "type": "array", "items": { "$ref": "#/components/schemas/Job" } },
                            "jobs": { "type": "array", "items": { "$ref": "#/components/schemas/Job" } },
                            "plan": { "$ref": "#/components/schemas/Plan" }
                        }
                    },
                    "Job": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string" },
                            "plan": { "$ref": "#/components/schemas/Plan" },
                            "project": { "$ref": "#/components/schemas/Project" }
                        }
                    },
                    "Plan": {
                        "type": "object",
                        "properties": {
                            "job": { "$ref": "#/components/schemas/Job" },
                            "master": { "$ref": "#/components/schemas/Plan" },
                            "name": { "type": "string" },
                            "project": { "$ref": "#/components/schemas/Project" }
                        }
                    },
                    "Project": {
                        "type": "object",
                        "properties": {
                            "info": { "$ref": "#/components/schemas/AgentInfo" },
                            "jobs": { "type": "array", "items": { "$ref": "#/components/schemas/Job" } },
                            "name": { "type": "string" },
                            "plan": { "$ref": "#/components/schemas/Plan" }
                        }
                    }
                }
            }
        }"##,
    )
    .unwrap();
    let install_out = run_cli(
        &dir,
        &["api", "install", "cyclic", spec_path.to_str().unwrap()],
        None,
    );
    assert!(
        install_out.status.success(),
        "{}",
        String::from_utf8_lossy(&install_out.stderr)
    );

    let out = run_cli(
        &dir,
        &[
            "cyclic",
            "default",
            "get-agent-information",
            "--agent-id",
            "1",
            "--help",
        ],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("AgentInfo (object) {"), "{stdout}");
    assert_eq!(stdout.matches("Plan (object) {").count(), 1, "{stdout}");
    assert!(stdout.contains("(see above)"), "{stdout}");
    assert!(stdout.contains("(recursive)"), "{stdout}");
    assert!(stdout.lines().count() < 200, "{stdout}");
    assert!(!stdout.contains("$ref"), "{stdout}");
}
