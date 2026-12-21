use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn top_level_help_lists_command_groups() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("subscribers"))
        .stdout(predicate::str::contains("newsletters"))
        .stdout(predicate::str::contains("media-library"))
        .stdout(predicate::str::contains("automatic-newsletters"))
        .stdout(predicate::str::contains("webhooks"))
        .stdout(predicate::str::contains("--compact-json"))
        .stdout(predicate::str::contains("--plain"))
        .stdout(predicate::str::contains("--no-colour"))
        .stdout(predicate::str::contains("completions"))
        .stdout(predicate::str::contains("config"));
}

#[test]
fn attachment_upload_help_describes_content_type_override() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.args(["newsletters", "attachments", "upload", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--content-type"));
}

#[test]
fn nested_help_is_available() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.args(["subscribers", "list", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--page"))
        .stdout(predicate::str::contains("--filter"))
        .stdout(predicate::str::contains("--sort"));
}

#[test]
fn newsletters_help_lists_pin_commands() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.args(["newsletters", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("pin"))
        .stdout(predicate::str::contains("unpin"))
        .stdout(predicate::str::contains("archive"))
        .stdout(predicate::str::contains("unarchive"))
        .stdout(predicate::str::contains("duplicate"))
        .stdout(predicate::str::contains("send-to-new-subscribers"));
}

#[test]
fn account_help_lists_social_links_command() {
    let mut account = Command::cargo_bin("bt").unwrap();
    account
        .args(["account", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("social-links"));

    let mut social_links = Command::cargo_bin("bt").unwrap();
    social_links
        .args(["account", "social-links", "update", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--bandcamp"))
        .stdout(predicate::str::contains("--bluesky"))
        .stdout(predicate::str::contains("--clear"));
}

#[test]
fn webhooks_help_lists_webhook_commands() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.args(["webhooks", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("list"))
        .stdout(predicate::str::contains("create"))
        .stdout(predicate::str::contains("update"))
        .stdout(predicate::str::contains("rotate-signing-secret"));
}

#[test]
fn ordered_resource_help_lists_sort_options() {
    let mut automatic = Command::cargo_bin("bt").unwrap();
    automatic
        .args(["automatic-newsletters", "list", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--sort"))
        .stdout(predicate::str::contains("created-asc"));

    let mut collaborators = Command::cargo_bin("bt").unwrap();
    collaborators
        .args(["newsletters", "collaborators", "list", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--sort"))
        .stdout(predicate::str::contains("email-desc"));

    let mut webhooks = Command::cargo_bin("bt").unwrap();
    webhooks
        .args(["webhooks", "list", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--sort"))
        .stdout(predicate::str::contains("name-desc"));
}

#[test]
fn config_commands_do_not_require_token() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");

    let mut set = Command::cargo_bin("bt").unwrap();
    set.args([
        "--config",
        config.to_str().unwrap(),
        "config",
        "set-api-url",
        "http://localhost:3000/api/v1/",
    ])
    .assert()
    .success();

    let mut show = Command::cargo_bin("bt").unwrap();
    show.args(["--config", config.to_str().unwrap(), "config", "show"])
        .assert()
        .success()
        .stdout(predicate::str::contains("http://localhost:3000/api/v1"));
}

#[test]
fn config_output_preference_can_be_set_and_unset() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");

    let mut set = Command::cargo_bin("bt").unwrap();
    set.args([
        "--config",
        config.to_str().unwrap(),
        "config",
        "set-output",
        "plain",
    ])
    .assert()
    .success();

    let mut show = Command::cargo_bin("bt").unwrap();
    show.args(["--config", config.to_str().unwrap(), "config", "show"])
        .assert()
        .success()
        .stdout(predicate::str::contains("plain"));

    let mut unset = Command::cargo_bin("bt").unwrap();
    unset
        .args([
            "--config",
            config.to_str().unwrap(),
            "config",
            "unset",
            "output",
        ])
        .assert()
        .success();

    let mut show = Command::cargo_bin("bt").unwrap();
    show.args([
        "--config",
        config.to_str().unwrap(),
        "--plain",
        "config",
        "show",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("output     : -"));
}

#[test]
fn completions_command_does_not_require_token() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.args(["completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("#compdef bt"))
        .stdout(predicate::str::contains("newsletters"));
}

#[test]
fn api_commands_require_token() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");

    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.env_remove("BANDTOOLS_API_TOKEN")
        .env_remove("BT_API_TOKEN")
        .args(["--config", config.to_str().unwrap(), "subscribers", "list"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing BandTools API token"));
}
#[test]
fn media_library_help_lists_commands_and_upload_options() {
    Command::cargo_bin("bt")
        .unwrap()
        .args(["media-library", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("download-url"))
        .stdout(predicate::str::contains("update-tags"))
        .stdout(predicate::str::contains("deletion"));

    Command::cargo_bin("bt")
        .unwrap()
        .args(["media-library", "upload", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--content-type"))
        .stdout(predicate::str::contains("--tag"))
        .stdout(predicate::str::contains("--mode"))
        .stdout(predicate::str::contains("inline"))
        .stdout(predicate::str::contains("batch"));
}

#[test]
fn help_lists_expanded_api_commands() {
    for (args, commands) in [
        (
            vec!["subscribers", "--help"],
            vec!["deliveries", "activity", "export", "bulk-delete"],
        ),
        (vec!["account", "--help"], vec!["usage", "share", "send-to"]),
        (
            vec!["newsletters", "--help"],
            vec![
                "appeal",
                "withdraw",
                "deliveries",
                "render-preview",
                "delete-drafts",
                "bulk-delete",
            ],
        ),
        (
            vec!["media-library", "--help"],
            vec!["preview-url", "thumbnail", "duplicates"],
        ),
        (
            vec!["newsletters", "collaborators", "--help"],
            vec!["resend"],
        ),
        (
            vec!["account", "confirmation-email", "--help"],
            vec!["preview"],
        ),
        (
            vec!["account", "pages", "subscribe", "--help"],
            vec!["preview"],
        ),
    ] {
        let mut assert = Command::cargo_bin("bt")
            .unwrap()
            .args(&args)
            .assert()
            .success();
        for command in commands {
            assert = assert.stdout(predicate::str::contains(command));
        }
    }
}

#[test]
fn newsletters_create_help_describes_idempotency_key() {
    let mut cmd = Command::cargo_bin("bt").unwrap();
    cmd.args(["newsletters", "create", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--idempotency-key <KEY>"))
        .stdout(predicate::str::contains("expire after 24 hours"));
}
