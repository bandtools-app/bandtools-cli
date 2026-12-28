use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::json;
use std::fs;
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

fn bt(server: &MockServer) -> Command {
    let mut command = Command::cargo_bin("bt").unwrap();
    command.args([
        "--api-url",
        &server.uri(),
        "--api-token",
        "token",
        "--compact-json",
    ]);
    command
}

/// Match the whole query string, so unexpected parameters fail the test.
fn query_is(expected: &'static str) -> impl Fn(&Request) -> bool {
    move |request: &Request| request.url.query().unwrap_or("") == expected
}

async fn expect_get(server: &MockServer, route: &str, query: &'static str) {
    Mock::given(method("GET"))
        .and(path(route))
        .and(header("authorization", "Bearer token"))
        .and(query_is(query))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .expect(1)
        .mount(server)
        .await;
}

async fn expect_post(server: &MockServer, route: &str, body: Option<serde_json::Value>) {
    let mock = Mock::given(method("POST"))
        .and(path(route))
        .and(header("authorization", "Bearer token"));
    let mock = match body {
        Some(body) => mock.and(body_json(body)),
        None => mock,
    };
    mock.respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "ok": true } })))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn subscriber_search_deliveries_and_activity_send_documented_query_params() {
    let server = MockServer::start().await;
    expect_get(&server, "/subscribers", "per_page=10&q=fan%40").await;
    expect_get(
        &server,
        "/subscribers/sub_1/deliveries",
        "page=2&per_page=5&sort=sent_asc",
    )
    .await;
    expect_get(
        &server,
        "/subscribers/activity",
        "page=3&action=Unsubscribed",
    )
    .await;

    bt(&server)
        .args([
            "subscribers",
            "list",
            "--per-page",
            "10",
            "--search",
            "fan@",
        ])
        .assert()
        .success();
    bt(&server)
        .args([
            "subscribers",
            "deliveries",
            "sub_1",
            "--page",
            "2",
            "--per-page",
            "5",
            "--sort",
            "sent-asc",
        ])
        .assert()
        .success();
    bt(&server)
        .args([
            "subscribers",
            "activity",
            "--page",
            "3",
            "--action",
            "unsubscribed",
        ])
        .assert()
        .success();
}

#[tokio::test]
async fn subscriber_export_prints_json_rows_and_writes_csv_files() {
    let server = MockServer::start().await;
    let rows =
        json!([{ "email_address": "fan@example.com", "subscribe_date": "2026-12-01T10:00:00Z" }]);
    let csv = "email_address,subscribe_date\nfan@example.com,2026-12-01\n";
    Mock::given(method("GET"))
        .and(path("/subscribers/export"))
        .and(query_is("format=json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(rows))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/subscribers/export"))
        .and(query_is("format=csv"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(csv, "text/csv"))
        .expect(2)
        .mount(&server)
        .await;

    bt(&server)
        .args(["subscribers", "export"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            r#"{"data":[{"email_address":"fan@example.com""#,
        ));
    bt(&server)
        .args(["subscribers", "export", "--format", "csv"])
        .assert()
        .success()
        .stdout(predicate::eq(csv));

    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("subscribers.csv");
    bt(&server)
        .args(["subscribers", "export", "--format", "csv", "--output"])
        .arg(&output)
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            r#""byte_size":{}"#,
            csv.len()
        )));
    assert_eq!(fs::read_to_string(output).unwrap(), csv);
}

#[tokio::test]
async fn subscriber_export_rate_limits_report_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subscribers/export"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "3600")
                .set_body_json(json!({
                    "error": { "code": "rate_limited", "message": "Too many exports" }
                })),
        )
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["subscribers", "export"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("rate_limited"))
        .stderr(predicate::str::contains("Retry-After: 3600"));
}

#[tokio::test]
async fn adding_a_subscriber_at_the_confirmation_limit_reports_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/subscribers"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "3600")
                .set_body_json(json!({
                    "error": {
                        "code": "confirmation_limit_reached",
                        "message": "Confirmation email limit reached for this address.",
                        "details": []
                    }
                })),
        )
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["subscribers", "add", "--email-address", "fan@example.com"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("confirmation_limit_reached"))
        .stderr(predicate::str::contains("Retry-After: 3600"));
}

#[tokio::test]
async fn account_usage_share_and_send_to_use_documented_routes() {
    let server = MockServer::start().await;
    expect_get(&server, "/account/usage", "").await;
    expect_get(&server, "/account/share", "").await;
    expect_get(&server, "/account/send-to-settings", "").await;
    Mock::given(method("PATCH"))
        .and(path("/account/send-to-settings"))
        .and(body_json(
            json!({ "send_to_settings": { "send_to_public": true } }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": {} })))
        .expect(1)
        .mount(&server)
        .await;
    expect_post(&server, "/account/send-to-settings/regenerate", None).await;

    for args in [
        vec!["account", "usage"],
        vec!["account", "share"],
        vec!["account", "send-to", "get"],
        vec![
            "account",
            "send-to",
            "update",
            "--data",
            r#"{"send_to_public":true}"#,
        ],
        vec!["account", "send-to", "regenerate"],
    ] {
        bt(&server).args(args).assert().success();
    }
}

#[tokio::test]
async fn page_design_and_confirmation_email_previews_wrap_request_bodies() {
    let server = MockServer::start().await;
    expect_post(
        &server,
        "/account/archive-page/preview",
        Some(json!({ "archive_page": { "content": "<p>Hi</p>" } })),
    )
    .await;
    expect_post(
        &server,
        "/account/confirmation-email/preview",
        Some(json!({ "confirmation_email": { "subject": "Confirm" } })),
    )
    .await;

    bt(&server)
        .args([
            "account",
            "pages",
            "archive",
            "preview",
            "--data",
            r#"{"content":"<p>Hi</p>"}"#,
        ])
        .assert()
        .success();
    bt(&server)
        .args([
            "account",
            "confirmation-email",
            "preview",
            "--data",
            r#"{"confirmation_email":{"subject":"Confirm"}}"#,
        ])
        .assert()
        .success();
}

#[tokio::test]
async fn newsletter_list_filters_and_deliveries_send_documented_query_params() {
    let server = MockServer::start().await;
    expect_get(
        &server,
        "/newsletters",
        "per_page=1&status=sent&archived=true",
    )
    .await;
    expect_get(&server, "/newsletters", "status=held&open_review=true").await;
    expect_get(&server, "/newsletters", "status=draft&sort=updated_desc").await;
    expect_get(
        &server,
        "/newsletters/nws_1/deliveries",
        "page=2&filter=permanent_fail&q=example",
    )
    .await;

    for args in [
        vec![
            "newsletters",
            "list",
            "--status",
            "sent",
            "--per-page",
            "1",
            "--archived",
        ],
        vec!["newsletters", "list", "--status", "held", "--open-review"],
        vec![
            "newsletters",
            "list",
            "--status",
            "draft",
            "--sort",
            "updated_desc",
        ],
        vec![
            "newsletters",
            "deliveries",
            "nws_1",
            "--page",
            "2",
            "--filter",
            "permanent-fail",
            "--search",
            "example",
        ],
    ] {
        bt(&server).args(args).assert().success();
    }
}

#[tokio::test]
async fn newsletter_review_actions_previews_and_invitation_resends_use_documented_routes() {
    let server = MockServer::start().await;
    expect_post(&server, "/newsletters/nws_1/appeal", None).await;
    expect_post(&server, "/newsletters/nws_1/withdraw", None).await;
    expect_post(&server, "/newsletters/nws_1/collaborators/7/resend", None).await;
    expect_post(
        &server,
        "/newsletters/rendered-preview",
        Some(json!({ "subject": "Hello", "message": "<p>Hi</p>" })),
    )
    .await;

    for args in [
        vec!["newsletters", "appeal", "nws_1"],
        vec!["newsletters", "withdraw", "nws_1"],
        vec!["newsletters", "collaborators", "resend", "nws_1", "7"],
        vec![
            "newsletters",
            "render-preview",
            "--data",
            r#"{"subject":"Hello","message":"<p>Hi</p>"}"#,
        ],
    ] {
        bt(&server).args(args).assert().success();
    }
}

#[tokio::test]
async fn newsletter_appeal_conflicts_report_the_review_message() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/newsletters/nws_1/appeal"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": { "code": "conflict", "message": "The appeal window has closed" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["newsletters", "appeal", "nws_1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("409"))
        .stderr(predicate::str::contains("The appeal window has closed"));
}

#[tokio::test]
async fn delete_drafts_requires_confirmation_then_deletes_unscheduled_drafts() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/newsletters"))
        .and(query_is("status=draft&confirm=true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "removed": 2 } })))
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["newsletters", "delete-drafts"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("requires --confirm"));
    bt(&server)
        .args(["newsletters", "delete-drafts", "--confirm"])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""removed":2"#));
}

#[tokio::test]
async fn media_untagged_filter_conflicts_with_tags() {
    let server = MockServer::start().await;
    expect_get(&server, "/media-library", "untagged=1").await;

    bt(&server)
        .args(["media-library", "list", "--untagged"])
        .assert()
        .success();
    bt(&server)
        .args(["media-library", "list", "--untagged", "--tag", "live"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[tokio::test]
async fn media_duplicates_describes_local_files_and_pairs_matches_with_them() {
    let server = MockServer::start().await;
    let directory = tempfile::tempdir().unwrap();
    let poster = directory.path().join("poster.png");
    let track = directory.path().join("track.mp3");
    fs::write(&poster, "abc").unwrap();
    fs::write(&track, "abcd").unwrap();

    Mock::given(method("POST"))
        .and(path("/media-library/duplicates"))
        .and(body_json(json!({
            "files": [
                { "checksum": "kAFQmDzST7DWlj99KOF/cg==", "byte_size": 3, "content_type": "image/png" },
                { "checksum": "4vxxTEcn7pOV8yTNLn8zHw==", "byte_size": 4, "content_type": "audio/mpeg" }
            ]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": { "matches": [{ "id": "med_1", "filename": "poster.png", "removed": false }, null] }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let assert = bt(&server)
        .args(["media-library", "duplicates", "--file"])
        .arg(&poster)
        .arg("--file")
        .arg(&track)
        .assert()
        .success();
    let output: serde_json::Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    assert_eq!(output["data"][0]["id"], "med_1");
    assert_eq!(output["data"][0]["removed"], false);
    assert_eq!(output["data"][1]["file"], track.display().to_string());
    assert!(output["data"][1]["id"].is_null());
}

#[tokio::test]
async fn media_duplicates_accepts_a_raw_json_body() {
    let server = MockServer::start().await;
    let body = json!({
        "files": [{ "checksum": "kAFQmDzST7DWlj99KOF/cg==", "byte_size": 3, "content_type": "image/png" }]
    });
    expect_post(&server, "/media-library/duplicates", Some(body.clone())).await;

    bt(&server)
        .args(["media-library", "duplicates", "--data", &body.to_string()])
        .assert()
        .success();
}

#[tokio::test]
async fn media_thumbnail_writes_the_image_and_preview_url_stops_at_the_redirect() {
    let server = MockServer::start().await;
    let location = format!("{}/signed-preview", server.uri());
    Mock::given(method("GET"))
        .and(path("/media-library/med_1/thumbnail"))
        .and(header("authorization", "Bearer token"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(b"RIFF".to_vec(), "image/webp"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/media-library/med_1/preview"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", location.as_str()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/signed-preview"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("thumb.webp");
    bt(&server)
        .args(["media-library", "thumbnail", "med_1", "--output"])
        .arg(&output)
        .assert()
        .success();
    assert_eq!(fs::read(output).unwrap(), b"RIFF");

    bt(&server)
        .args(["media-library", "preview-url", "med_1"])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(r#""url":"{location}""#)));
}

#[tokio::test]
async fn media_thumbnail_reports_missing_thumbnails() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/media-library/med_1/thumbnail"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": { "code": "not_found", "message": "Not found" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("thumb.webp");
    bt(&server)
        .args(["media-library", "thumbnail", "med_1", "--output"])
        .arg(&output)
        .assert()
        .failure()
        .stderr(predicate::str::contains("404"));
    assert!(!output.exists());
}

#[test]
fn connection_failures_are_reported_for_downloads() {
    Command::cargo_bin("bt")
        .unwrap()
        .args([
            "--api-url",
            "http://127.0.0.1:9",
            "--api-token",
            "token",
            "subscribers",
            "export",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("request failed"));
}

#[tokio::test]
async fn bulk_delete_posts_ids_from_arguments_and_files() {
    let server = MockServer::start().await;
    expect_post(
        &server,
        "/subscribers/bulk-delete",
        Some(json!({ "ids": ["hash_1", "hash_2"] })),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/newsletters/bulk-delete"))
        .and(body_json(
            json!({ "ids": ["nws_1", "nws_sent", "nws_gone"] }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": { "removed": 1, "skipped": ["nws_sent"], "not_found": ["nws_gone"] }
        })))
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["subscribers", "bulk-delete", "hash_1", "hash_2"])
        .assert()
        .success();

    let directory = tempfile::tempdir().unwrap();
    let ids = directory.path().join("ids.txt");
    fs::write(&ids, "nws_sent\nnws_gone\n").unwrap();
    bt(&server)
        .args(["newsletters", "bulk-delete", "nws_1", "--ids-file"])
        .arg(&ids)
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""skipped":["nws_sent"]"#))
        .stdout(predicate::str::contains(r#""not_found":["nws_gone"]"#));
}

#[tokio::test]
async fn bulk_delete_requires_ids_and_reports_validation_errors() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/subscribers/bulk-delete"))
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({
            "error": { "code": "validation_failed", "message": "Provide between 1 and 500 ids" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["newsletters", "bulk-delete"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("required"));
    bt(&server)
        .args(["subscribers", "bulk-delete", "hash_1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("validation_failed"))
        .stderr(predicate::str::contains("Provide between 1 and 500 ids"));
}

#[tokio::test]
async fn draft_deletion_reports_drafts_someone_else_is_editing() {
    let server = MockServer::start().await;
    let locked = json!([{ "id": "nws_locked", "subject": "Tour diary" }]);
    Mock::given(method("DELETE"))
        .and(path("/newsletters"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": { "removed": 2, "locked": locked }
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/newsletters/bulk-delete"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": { "removed": 1, "skipped": ["nws_locked"], "locked": locked, "not_found": [] }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let expected = r#""locked":[{"id":"nws_locked","subject":"Tour diary"}]"#;
    bt(&server)
        .args(["newsletters", "delete-drafts", "--confirm"])
        .assert()
        .success()
        .stdout(predicate::str::contains(expected));
    bt(&server)
        .args(["newsletters", "bulk-delete", "nws_1", "nws_locked"])
        .assert()
        .success()
        .stdout(predicate::str::contains(expected));
}

#[tokio::test]
async fn deleting_a_draft_someone_else_is_editing_reports_the_lock() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/newsletters/nws_locked"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "error": {
                "code": "locked",
                "message": "Someone else is editing this draft. It has been kept."
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["newsletters", "delete", "nws_locked"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("409"))
        .stderr(predicate::str::contains("(locked)"))
        .stderr(predicate::str::contains("Someone else is editing"));
}

#[tokio::test]
async fn import_status_reports_rows_left_out_at_the_subscriber_limit() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/subscribers/imports/imp_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": {
                "id": "imp_1",
                "status": "completed",
                "skipped_count": 1,
                "left_out_rows_count": 12
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    bt(&server)
        .args(["subscribers", "imports", "status", "imp_1"])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""left_out_rows_count":12"#));
}
