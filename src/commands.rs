use std::{
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use base64::{Engine, prelude::BASE64_STANDARD};
use clap::CommandFactory;
use clap_complete::generate;
use md5::{Digest, Md5};
use reqwest::Method;
use serde_json::{Map, Value, json};

use crate::{
    api::{ApiClient, Body, QueryParams, ensure_no_body, json_from_data, response_json},
    cli::*,
    config::{self, ConfigOverrides, FileConfig, OutputPreference},
    output::{OutputFormat, print_value},
};

pub fn run(cli: Cli) -> Result<()> {
    let Cli {
        api_token,
        api_url,
        config: config_path,
        json,
        compact_json,
        plain,
        no_colour,
        command,
    } = cli;

    let cli_format = cli_output_format(json, compact_json, plain);

    match command {
        Command::Config(command) => run_config(command, config_path, cli_format, no_colour),
        Command::Completions(command) => {
            let mut clap_command = Cli::command();
            generate(
                command.shell,
                &mut clap_command,
                "bt",
                &mut std::io::stdout(),
            );
            Ok(())
        }
        command => {
            let config = config::resolve(ConfigOverrides {
                api_token,
                api_url,
                config_path,
            })?;
            let format =
                cli_format.unwrap_or_else(|| preferred_output_format(config.output, no_colour));
            let client = ApiClient::new(&config)?;

            match command {
                Command::Subscribers(command) => subscribers(&client, format, command),
                Command::Account(command) => account(&client, format, command),
                Command::Newsletters(command) => newsletters(&client, format, command),
                Command::MediaLibrary(command) => media_library(&client, format, command),
                Command::SharedNewsletters(command) => shared_newsletters(&client, format, command),
                Command::AutomaticNewsletters(command) => {
                    automatic_newsletters(&client, format, command)
                }
                Command::Webhooks(command) => webhooks(&client, format, command),
                Command::Config(_) | Command::Completions(_) => unreachable!("handled above"),
            }
        }
    }
}

fn run_config(
    command: ConfigCommand,
    cli_path: Option<PathBuf>,
    cli_format: Option<OutputFormat>,
    no_colour: bool,
) -> Result<()> {
    let path = config::config_path(cli_path)?;
    let mut file = config::load(&path)?;
    let format = cli_format.unwrap_or_else(|| preferred_output_format(file.output, no_colour));

    match command.command {
        ConfigSubcommand::Path => {
            println!("{}", path.display());
        }
        ConfigSubcommand::Show => {
            let value = json!({
                "config_path": path,
                "api_token": file.api_token.as_ref().map(|_| "<configured>"),
                "api_url": file.api_url,
                "output": file.output.map(OutputPreference::as_config_value),
            });
            print_value(format, &value)?;
        }
        ConfigSubcommand::SetToken { api_token } => {
            file.api_token = Some(api_token);
            config::save(&path, &file)?;
            println!("Updated {}", path.display());
        }
        ConfigSubcommand::SetApiUrl { api_url } => {
            file.api_url = Some(config::normalise_api_url(&api_url)?);
            config::save(&path, &file)?;
            println!("Updated {}", path.display());
        }
        ConfigSubcommand::SetOutput { output } => {
            file.output = Some(output.into());
            config::save(&path, &file)?;
            println!("Updated {}", path.display());
        }
        ConfigSubcommand::Unset { key } => {
            match key {
                ConfigKey::ApiToken => file.api_token = None,
                ConfigKey::ApiUrl => file.api_url = None,
                ConfigKey::Output => file.output = None,
            }
            config::save(&path, &file)?;
            println!("Updated {}", path.display());
        }
    }

    Ok(())
}

fn cli_output_format(json: bool, compact_json: bool, plain: bool) -> Option<OutputFormat> {
    if compact_json {
        Some(OutputFormat::Json { pretty: false })
    } else if json {
        Some(OutputFormat::Json { pretty: true })
    } else if plain {
        Some(OutputFormat::Plain)
    } else {
        None
    }
}

fn preferred_output_format(output: Option<OutputPreference>, no_colour: bool) -> OutputFormat {
    match output {
        Some(OutputPreference::Plain) => OutputFormat::Plain,
        Some(OutputPreference::Json) => OutputFormat::Json { pretty: true },
        Some(OutputPreference::CompactJson) => OutputFormat::Json { pretty: false },
        Some(OutputPreference::Tui) | None => OutputFormat::Tui { colour: !no_colour },
    }
}

fn subscribers(
    client: &ApiClient,
    format: OutputFormat,
    command: SubscribersCommand,
) -> Result<()> {
    match command.command {
        SubscribersSubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            query.push_opt("filter", args.filter.as_ref().map(value_enum_string));
            query.push_opt("q", args.search);
            print_response(
                client,
                format,
                Method::GET,
                "/subscribers",
                query,
                Body::Empty,
            )
        }
        SubscribersSubcommand::Get(args) => print_response(
            client,
            format,
            Method::GET,
            &format!("/subscribers/{}", segment(&args.id)),
            QueryParams::default(),
            Body::Empty,
        ),
        SubscribersSubcommand::Add(args) => {
            let body = json!({ "email_address": args.email_address });
            print_response(
                client,
                format,
                Method::POST,
                "/subscribers",
                QueryParams::default(),
                Body::Json(&body),
            )
        }
        SubscribersSubcommand::Delete(args) => print_response_empty_ok(
            client,
            format,
            Method::DELETE,
            &format!("/subscribers/{}", segment(&args.id)),
            QueryParams::default(),
        ),
        SubscribersSubcommand::DeleteAll(args) => {
            if !args.confirm {
                bail!("delete-all requires --confirm");
            }
            let mut query = QueryParams::default();
            query.push("confirm", "true");
            print_response(
                client,
                format,
                Method::DELETE,
                "/subscribers",
                query,
                Body::Empty,
            )
        }
        SubscribersSubcommand::BulkDelete(args) => {
            bulk_delete(client, format, "/subscribers/bulk-delete", args)
        }
        SubscribersSubcommand::Deliveries(args) => {
            let mut query = page_query(args.page);
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            print_response(
                client,
                format,
                Method::GET,
                &format!("/subscribers/{}/deliveries", segment(&args.id)),
                query,
                Body::Empty,
            )
        }
        SubscribersSubcommand::Activity(args) => {
            let mut query = page_query(args.page);
            query.push_opt("action", args.action.map(SubscriberAction::api_value));
            print_response(
                client,
                format,
                Method::GET,
                "/subscribers/activity",
                query,
                Body::Empty,
            )
        }
        SubscribersSubcommand::Export(args) => export_subscribers(client, format, args),
        SubscribersSubcommand::Imports(imports) => match imports.command {
            ImportsSubcommand::Create(args) => {
                if let Some(file) = args.file {
                    let response =
                        client.multipart_post_file("/subscribers/imports", "file", file, None)?;
                    print_value(format, &response_json(response))
                } else if !args.email_address.is_empty() {
                    let body = json!({ "email_addresses": args.email_address });
                    print_response(
                        client,
                        format,
                        Method::POST,
                        "/subscribers/imports",
                        QueryParams::default(),
                        Body::Json(&body),
                    )
                } else {
                    bail!("import create requires --file or at least one --email-address")
                }
            }
            ImportsSubcommand::Status(args) => print_response(
                client,
                format,
                Method::GET,
                &format!("/subscribers/imports/{}", segment(&args.id)),
                QueryParams::default(),
                Body::Empty,
            ),
        },
    }
}

fn bulk_delete(
    client: &ApiClient,
    format: OutputFormat,
    path: &str,
    args: BulkDeleteArgs,
) -> Result<()> {
    let body = json!({ "ids": bulk_ids(args)? });
    print_response(
        client,
        format,
        Method::POST,
        path,
        QueryParams::default(),
        Body::Json(&body),
    )
}

/// Combine IDs from arguments and `--ids-file`, skipping blank lines.
fn bulk_ids(args: BulkDeleteArgs) -> Result<Vec<String>> {
    let mut ids = args.ids;
    if let Some(path) = args.ids_file {
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read IDs from {}", path.display()))?;
        ids.extend(
            contents
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string),
        );
    }
    if ids.is_empty() {
        bail!("bulk-delete requires at least one ID");
    }
    Ok(ids)
}

fn export_subscribers(
    client: &ApiClient,
    format: OutputFormat,
    args: SubscriberExportArgs,
) -> Result<()> {
    let mut query = QueryParams::default();
    query.push("format", value_enum_string(&args.format));
    let bytes = client.download("/subscribers/export", &query)?;

    if let Some(path) = args.output {
        return write_output_file(format, &path, &bytes);
    }
    if args.format == ExportFormat::Json {
        let rows: Value = serde_json::from_slice(&bytes).context("failed to parse JSON export")?;
        return print_value(format, &json!({ "data": rows }));
    }

    std::io::stdout()
        .write_all(&bytes)
        .context("failed to write export to standard output")
}

fn write_output_file(format: OutputFormat, path: &Path, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, bytes).with_context(|| format!("failed to write {}", path.display()))?;
    print_value(
        format,
        &json!({ "data": { "path": path, "byte_size": bytes.len() } }),
    )
}

fn account(client: &ApiClient, format: OutputFormat, command: AccountCommand) -> Result<()> {
    match command.command {
        AccountSubcommand::Get => print_response(
            client,
            format,
            Method::GET,
            "/account",
            QueryParams::default(),
            Body::Empty,
        ),
        AccountSubcommand::Update(args) => patch_json(client, format, "/account", "account", args),
        AccountSubcommand::SocialLinks(command) => account_social_links(client, format, command),
        AccountSubcommand::Picture(command) => match command.command {
            PictureSubcommand::Get => print_response(
                client,
                format,
                Method::GET,
                "/account/picture",
                QueryParams::default(),
                Body::Empty,
            ),
            PictureSubcommand::Upload(args) => {
                let response =
                    client.multipart_file("/account/picture", "picture", args.picture)?;
                print_value(format, &response_json(response))
            }
            PictureSubcommand::Delete => print_response_empty_ok(
                client,
                format,
                Method::DELETE,
                "/account/picture",
                QueryParams::default(),
            ),
        },
        AccountSubcommand::Settings(command) => simple_json_resource(
            client,
            format,
            "/account/settings",
            "settings",
            command.command,
        ),
        AccountSubcommand::NewsletterSettings(command) => simple_json_resource(
            client,
            format,
            "/account/newsletter-settings",
            "newsletter_settings",
            command.command,
        ),
        AccountSubcommand::Themes(command) => themes(client, format, command),
        AccountSubcommand::Pages(command) => pages(client, format, command),
        AccountSubcommand::ConfirmationEmail(command) => {
            const ROOT: &str = "/account/confirmation-email";
            const KEY: &str = "confirmation_email";
            match command.command {
                ConfirmationEmailSubcommand::Get => {
                    simple_json_resource(client, format, ROOT, KEY, SimpleJsonSubcommand::Get)
                }
                ConfirmationEmailSubcommand::Update(args) => simple_json_resource(
                    client,
                    format,
                    ROOT,
                    KEY,
                    SimpleJsonSubcommand::Update(args),
                ),
                ConfirmationEmailSubcommand::Preview(args) => {
                    post_json(client, format, &format!("{ROOT}/preview"), KEY, args)
                }
            }
        }
        AccountSubcommand::Usage => print_response(
            client,
            format,
            Method::GET,
            "/account/usage",
            QueryParams::default(),
            Body::Empty,
        ),
        AccountSubcommand::Share => print_response(
            client,
            format,
            Method::GET,
            "/account/share",
            QueryParams::default(),
            Body::Empty,
        ),
        AccountSubcommand::SendTo(command) => {
            const ROOT: &str = "/account/send-to-settings";
            match command.command {
                SendToSubcommand::Get => print_response(
                    client,
                    format,
                    Method::GET,
                    ROOT,
                    QueryParams::default(),
                    Body::Empty,
                ),
                SendToSubcommand::Update(args) => {
                    patch_json(client, format, ROOT, "send_to_settings", args)
                }
                SendToSubcommand::Regenerate => print_response(
                    client,
                    format,
                    Method::POST,
                    &format!("{ROOT}/regenerate"),
                    QueryParams::default(),
                    Body::Empty,
                ),
            }
        }
    }
}

fn account_social_links(
    client: &ApiClient,
    format: OutputFormat,
    command: SocialLinksCommand,
) -> Result<()> {
    match command.command {
        SocialLinksSubcommand::Get => {
            let response = client.request(
                Method::GET,
                "/account",
                &QueryParams::default(),
                Body::Empty,
            )?;
            let mut value = response_json(response);
            let social_links = value
                .pointer("/data/social_links")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if let Some(object) = value.as_object_mut() {
                object.insert("data".to_string(), social_links);
            }
            print_value(format, &value)
        }
        SocialLinksSubcommand::Update(args) => {
            let social_links = social_links_body(*args)?;
            let body = json!({ "account": { "social_links": social_links } });
            print_response(
                client,
                format,
                Method::PATCH,
                "/account",
                QueryParams::default(),
                Body::Json(&body),
            )
        }
    }
}

fn social_links_body(args: SocialLinksUpdateArgs) -> Result<Value> {
    let SocialLinksUpdateArgs {
        bandcamp,
        bluesky,
        facebook,
        instagram,
        soundcloud,
        spotify,
        tiktok,
        x,
        youtube,
        clear,
    } = args;

    let mut social_links = Map::new();
    push_social_link(&mut social_links, "bandcamp", bandcamp);
    push_social_link(&mut social_links, "bluesky", bluesky);
    push_social_link(&mut social_links, "facebook", facebook);
    push_social_link(&mut social_links, "instagram", instagram);
    push_social_link(&mut social_links, "soundcloud", soundcloud);
    push_social_link(&mut social_links, "spotify", spotify);
    push_social_link(&mut social_links, "tiktok", tiktok);
    push_social_link(&mut social_links, "x", x);
    push_social_link(&mut social_links, "youtube", youtube);

    for platform in clear {
        let key = platform.key();
        if social_links.contains_key(key) {
            bail!("cannot set and clear {key} in the same command");
        }
        social_links.insert(key.to_string(), Value::Null);
    }

    if social_links.is_empty() {
        bail!("social-links update requires at least one platform URL or --clear");
    }

    Ok(Value::Object(social_links))
}

fn push_social_link(social_links: &mut Map<String, Value>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        social_links.insert(key.to_string(), Value::String(value));
    }
}

fn themes(client: &ApiClient, format: OutputFormat, command: ThemesCommand) -> Result<()> {
    match command.command {
        ThemesSubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push_opt("filter", args.filter.as_ref().map(value_enum_string));
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            print_response(
                client,
                format,
                Method::GET,
                "/account/themes",
                query,
                Body::Empty,
            )
        }
        ThemesSubcommand::Create(args) => {
            post_json(client, format, "/account/themes", "theme", args)
        }
        ThemesSubcommand::Get(args) => print_response(
            client,
            format,
            Method::GET,
            &format!("/account/themes/{}", segment(&args.id)),
            QueryParams::default(),
            Body::Empty,
        ),
        ThemesSubcommand::Update(args) => patch_json_by_id(
            client,
            format,
            "/account/themes",
            &args.id,
            "theme",
            args.body,
        ),
        ThemesSubcommand::Delete(args) => print_response_empty_ok(
            client,
            format,
            Method::DELETE,
            &format!("/account/themes/{}", segment(&args.id)),
            QueryParams::default(),
        ),
    }
}

fn pages(client: &ApiClient, format: OutputFormat, command: PagesCommand) -> Result<()> {
    let (page, command) = match command.command {
        PagesSubcommand::Archive(command) => ("archive-page", command),
        PagesSubcommand::Subscribe(command) => ("subscribe-page", command),
        PagesSubcommand::Confirmation(command) => ("confirmation-page", command),
        PagesSubcommand::Unsubscribe(command) => ("unsubscribe-page", command),
    };
    let root = format!("/account/{page}");
    let body_key = page.replace('-', "_");

    match command.command {
        PageSubcommand::Get => print_response(
            client,
            format,
            Method::GET,
            &root,
            QueryParams::default(),
            Body::Empty,
        ),
        PageSubcommand::Update(args) => patch_json(client, format, &root, &body_key, args),
        PageSubcommand::Preview(args) => {
            post_json(client, format, &format!("{root}/preview"), &body_key, args)
        }
        PageSubcommand::UploadBackground(args) => {
            let response = client.multipart_file(
                &format!("{root}/background-image"),
                "background_image",
                args.background_image,
            )?;
            print_value(format, &response_json(response))
        }
        PageSubcommand::DeleteBackground => print_response_empty_ok(
            client,
            format,
            Method::DELETE,
            &format!("{root}/background-image"),
            QueryParams::default(),
        ),
    }
}

fn newsletters(
    client: &ApiClient,
    format: OutputFormat,
    command: NewslettersCommand,
) -> Result<()> {
    match command.command {
        NewslettersSubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push("status", value_enum_string(&args.status));
            query.push_opt("sort", args.sort);
            query.push_opt("archived", args.archived.then_some("true"));
            query.push_opt("open_review", args.open_review.then_some("true"));
            print_response(
                client,
                format,
                Method::GET,
                "/newsletters",
                query,
                Body::Empty,
            )
        }
        NewslettersSubcommand::Create(args) => {
            let body = json_from_data(args.body.data, args.body.data_file)?;
            let headers: Vec<(&str, &str)> = args
                .idempotency_key
                .as_deref()
                .map(|key| ("Idempotency-Key", key))
                .into_iter()
                .collect();
            let response = client.request_with_headers(
                Method::POST,
                "/newsletters",
                &QueryParams::default(),
                Body::Json(&body),
                &headers,
            )?;
            print_value(format, &response_json(response))
        }
        NewslettersSubcommand::Get(args) => get_by_id(client, format, "/newsletters", &args.id),
        NewslettersSubcommand::Update(args) => {
            let body = json_from_data(args.body.data, args.body.data_file)?;
            print_response(
                client,
                format,
                Method::PATCH,
                &format!("/newsletters/{}", segment(&args.id)),
                QueryParams::default(),
                Body::Json(&body),
            )
        }
        NewslettersSubcommand::Delete(args) => {
            delete_by_id(client, format, "/newsletters", &args.id)
        }
        NewslettersSubcommand::Archive(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "archive")
        }
        NewslettersSubcommand::Unarchive(args) => print_response(
            client,
            format,
            Method::DELETE,
            &format!("/newsletters/{}/archive", segment(&args.id)),
            QueryParams::default(),
            Body::Empty,
        ),
        NewslettersSubcommand::Duplicate(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "duplicate")
        }
        NewslettersSubcommand::Preview(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "preview")
        }
        NewslettersSubcommand::Send(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "send")
        }
        NewslettersSubcommand::SendToNewSubscribers(args) => action_by_id(
            client,
            format,
            "/newsletters",
            &args.id,
            "send-to-new-subscribers",
        ),
        NewslettersSubcommand::Pin(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "pin")
        }
        NewslettersSubcommand::Unpin(args) => print_response(
            client,
            format,
            Method::DELETE,
            &format!("/newsletters/{}/pin", segment(&args.id)),
            QueryParams::default(),
            Body::Empty,
        ),
        NewslettersSubcommand::Schedule(args) => {
            let body = json!({ "scheduled_for": args.scheduled_for });
            print_response(
                client,
                format,
                Method::POST,
                &format!("/newsletters/{}/schedule", segment(&args.id)),
                QueryParams::default(),
                Body::Json(&body),
            )
        }
        NewslettersSubcommand::CancelSchedule(args) => print_response(
            client,
            format,
            Method::DELETE,
            &format!("/newsletters/{}/schedule", segment(&args.id)),
            QueryParams::default(),
            Body::Empty,
        ),
        NewslettersSubcommand::Appeal(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "appeal")
        }
        NewslettersSubcommand::Withdraw(args) => {
            action_by_id(client, format, "/newsletters", &args.id, "withdraw")
        }
        NewslettersSubcommand::Deliveries(args) => {
            let mut query = page_query(args.page);
            query.push_opt("filter", args.filter.as_ref().map(value_enum_string));
            query.push_opt("q", args.search);
            print_response(
                client,
                format,
                Method::GET,
                &format!("/newsletters/{}/deliveries", segment(&args.id)),
                query,
                Body::Empty,
            )
        }
        NewslettersSubcommand::RenderPreview(args) => {
            let body = json_from_data(args.data, args.data_file)?;
            print_response(
                client,
                format,
                Method::POST,
                "/newsletters/rendered-preview",
                QueryParams::default(),
                Body::Json(&body),
            )
        }
        NewslettersSubcommand::BulkDelete(args) => {
            bulk_delete(client, format, "/newsletters/bulk-delete", args)
        }
        NewslettersSubcommand::DeleteDrafts(args) => {
            if !args.confirm {
                bail!("delete-drafts requires --confirm");
            }
            let mut query = QueryParams::default();
            query.push("status", "draft");
            query.push("confirm", "true");
            print_response(
                client,
                format,
                Method::DELETE,
                "/newsletters",
                query,
                Body::Empty,
            )
        }
        NewslettersSubcommand::Collaborators(command) => collaborators(client, format, command),
        NewslettersSubcommand::Lock(command) => locks(client, format, command),
        NewslettersSubcommand::Attachments(command) => match command.command {
            AttachmentsSubcommand::Upload(args) => {
                let response = client.multipart_post_file(
                    "/newsletters/attachments",
                    "file",
                    args.file,
                    args.content_type.as_deref(),
                )?;
                print_value(format, &response_json(response))
            }
        },
    }
}

fn media_library(
    client: &ApiClient,
    format: OutputFormat,
    command: MediaLibraryCommand,
) -> Result<()> {
    const ROOT: &str = "/media-library";

    match command.command {
        MediaLibrarySubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push_opt("status", args.status.as_ref().map(value_enum_string));
            query.push_opt("type", args.media_type.as_ref().map(value_enum_string));
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            query.push_opt("untagged", args.untagged.then_some("1"));
            for tag in args.tags {
                query.push("tags[]", tag);
            }
            print_response(client, format, Method::GET, ROOT, query, Body::Empty)
        }
        MediaLibrarySubcommand::Get(args) => get_by_id(client, format, ROOT, &args.id),
        MediaLibrarySubcommand::Upload(args) => {
            let mut fields = QueryParams::default();
            fields.push_opt("mode", args.mode.as_ref().map(value_enum_string));
            for tag in args.tags {
                fields.push("tags[]", tag);
            }
            let response = client.multipart_post_file_with_fields(
                ROOT,
                "file",
                args.upload.file,
                args.upload.content_type.as_deref(),
                fields,
            )?;
            print_value(format, &response_json(response))
        }
        MediaLibrarySubcommand::Enrol(args) => {
            let body = json_from_data(args.data, args.data_file)?;
            let response = client.enrol_upload(ROOT, &body)?;
            print_value(format, &response_json(response))
        }
        MediaLibrarySubcommand::Tags => print_response(
            client,
            format,
            Method::GET,
            "/media-library/tags",
            QueryParams::default(),
            Body::Empty,
        ),
        MediaLibrarySubcommand::Storage => print_response(
            client,
            format,
            Method::GET,
            "/media-library/storage",
            QueryParams::default(),
            Body::Empty,
        ),
        MediaLibrarySubcommand::UpdateTags(args) => {
            let body = json_from_data(args.body.data, args.body.data_file)?;
            print_response(
                client,
                format,
                Method::PATCH,
                &format!("{ROOT}/{}", segment(&args.id)),
                QueryParams::default(),
                Body::Json(&body),
            )
        }
        MediaLibrarySubcommand::Remove(args) => delete_by_id(client, format, ROOT, &args.id),
        MediaLibrarySubcommand::DownloadUrl(args) => {
            let location =
                client.redirect_location(&format!("{ROOT}/{}/download", segment(&args.id)))?;
            print_value(format, &json!({ "data": { "url": location } }))
        }
        MediaLibrarySubcommand::PreviewUrl(args) => {
            let location =
                client.redirect_location(&format!("{ROOT}/{}/preview", segment(&args.id)))?;
            print_value(format, &json!({ "data": { "url": location } }))
        }
        MediaLibrarySubcommand::Thumbnail(args) => {
            let bytes = client.download(
                &format!("{ROOT}/{}/thumbnail", segment(&args.id)),
                &QueryParams::default(),
            )?;
            write_output_file(format, &args.output, &bytes)
        }
        MediaLibrarySubcommand::Duplicates(args) => media_duplicates(client, format, args),
        MediaLibrarySubcommand::Restore(args) => {
            action_by_id(client, format, ROOT, &args.id, "restore")
        }
        MediaLibrarySubcommand::Purge(args) => {
            action_by_id(client, format, ROOT, &args.id, "purge")
        }
        MediaLibrarySubcommand::Deletion(args) => {
            get_by_id(client, format, "/media-library/deletions", &args.id)
        }
    }
}

fn media_duplicates(
    client: &ApiClient,
    format: OutputFormat,
    args: MediaDuplicatesArgs,
) -> Result<()> {
    const PATH: &str = "/media-library/duplicates";

    if args.files.is_empty() {
        let body = json_from_data(args.body.data, args.body.data_file)?;
        return print_response(
            client,
            format,
            Method::POST,
            PATH,
            QueryParams::default(),
            Body::Json(&body),
        );
    }

    let files = args
        .files
        .iter()
        .map(|path| duplicate_candidate(path))
        .collect::<Result<Vec<_>>>()?;
    let body = json!({ "files": files });
    let response = client.request(
        Method::POST,
        PATH,
        &QueryParams::default(),
        Body::Json(&body),
    )?;
    let mut value = response_json(response);

    // Pair each match with the local file it was checked for, in request order.
    let matches = value
        .pointer("/data/matches")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let rows: Vec<Value> = args
        .files
        .iter()
        .zip(matches)
        .map(|(path, matched)| {
            json!({
                "file": path.display().to_string(),
                "id": matched.get("id").cloned().unwrap_or(Value::Null),
                "filename": matched.get("filename").cloned().unwrap_or(Value::Null),
                "removed": matched.get("removed").cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    if let Some(object) = value.as_object_mut() {
        object.insert("data".to_string(), Value::Array(rows));
    }
    print_value(format, &value)
}

/// Describe a local file the way the duplicate check expects: a Base64 MD5
/// checksum, its size, and the content type an upload of it would use.
fn duplicate_candidate(path: &Path) -> Result<Value> {
    let bytes =
        std::fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    let checksum = BASE64_STANDARD.encode(Md5::digest(&bytes));
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    Ok(json!({
        "checksum": checksum,
        "byte_size": bytes.len(),
        "content_type": content_type.essence_str(),
    }))
}

fn collaborators(
    client: &ApiClient,
    format: OutputFormat,
    command: CollaboratorsCommand,
) -> Result<()> {
    match command.command {
        CollaboratorsSubcommand::List(args) => {
            let mut query = QueryParams::default();
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            print_response(
                client,
                format,
                Method::GET,
                &format!(
                    "/newsletters/{}/collaborators",
                    segment(&args.newsletter_id)
                ),
                query,
                Body::Empty,
            )
        }
        CollaboratorsSubcommand::Invite(args) => {
            let body = json!({ "email_address": args.email_address });
            print_response(
                client,
                format,
                Method::POST,
                &format!(
                    "/newsletters/{}/collaborators",
                    segment(&args.newsletter_id)
                ),
                QueryParams::default(),
                Body::Json(&body),
            )
        }
        CollaboratorsSubcommand::Resend(args) => print_response(
            client,
            format,
            Method::POST,
            &format!(
                "/newsletters/{}/collaborators/{}/resend",
                segment(&args.newsletter_id),
                args.id
            ),
            QueryParams::default(),
            Body::Empty,
        ),
        CollaboratorsSubcommand::Revoke(args) => print_response_empty_ok(
            client,
            format,
            Method::DELETE,
            &format!(
                "/newsletters/{}/collaborators/{}",
                segment(&args.newsletter_id),
                args.id
            ),
            QueryParams::default(),
        ),
    }
}

fn locks(client: &ApiClient, format: OutputFormat, command: LockCommand) -> Result<()> {
    match command.command {
        LockSubcommand::Acquire(args) => print_response(
            client,
            format,
            Method::POST,
            &format!("/newsletters/{}/lock", segment(&args.newsletter_id)),
            QueryParams::default(),
            Body::Empty,
        ),
        LockSubcommand::Release(args) => print_response_empty_ok(
            client,
            format,
            Method::DELETE,
            &format!("/newsletters/{}/lock", segment(&args.newsletter_id)),
            QueryParams::default(),
        ),
        LockSubcommand::Heartbeat(args) => print_response(
            client,
            format,
            Method::PATCH,
            &format!(
                "/newsletters/{}/lock/heartbeat",
                segment(&args.newsletter_id)
            ),
            QueryParams::default(),
            Body::Empty,
        ),
    }
}

fn shared_newsletters(
    client: &ApiClient,
    format: OutputFormat,
    command: SharedNewslettersCommand,
) -> Result<()> {
    match command.command {
        SharedNewslettersSubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push_opt("sort", args.sort);
            print_response(
                client,
                format,
                Method::GET,
                "/shared-newsletters",
                query,
                Body::Empty,
            )
        }
    }
}

fn webhooks(client: &ApiClient, format: OutputFormat, command: WebhooksCommand) -> Result<()> {
    match command.command {
        WebhooksSubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            print_response(client, format, Method::GET, "/webhooks", query, Body::Empty)
        }
        WebhooksSubcommand::Create(args) => post_json(client, format, "/webhooks", "webhook", args),
        WebhooksSubcommand::Get(args) => get_by_id(client, format, "/webhooks", &args.id),
        WebhooksSubcommand::Update(args) => {
            patch_json_by_id(client, format, "/webhooks", &args.id, "webhook", args.body)
        }
        WebhooksSubcommand::Delete(args) => delete_by_id(client, format, "/webhooks", &args.id),
        WebhooksSubcommand::RotateSigningSecret(args) => action_by_id(
            client,
            format,
            "/webhooks",
            &args.id,
            "rotate-signing-secret",
        ),
    }
}

fn automatic_newsletters(
    client: &ApiClient,
    format: OutputFormat,
    command: AutomaticNewslettersCommand,
) -> Result<()> {
    match command.command {
        AutomaticNewslettersSubcommand::List(args) => {
            let mut query = page_query(args.page);
            query.push_opt("sort", args.sort.as_ref().map(value_enum_string));
            print_response(
                client,
                format,
                Method::GET,
                "/automatic-newsletters",
                query,
                Body::Empty,
            )
        }
        AutomaticNewslettersSubcommand::Create(args) => post_json(
            client,
            format,
            "/automatic-newsletters",
            "automatic_newsletter",
            args,
        ),
        AutomaticNewslettersSubcommand::Get(args) => {
            get_by_id(client, format, "/automatic-newsletters", &args.id)
        }
        AutomaticNewslettersSubcommand::Update(args) => patch_json_by_id(
            client,
            format,
            "/automatic-newsletters",
            &args.id,
            "automatic_newsletter",
            args.body,
        ),
        AutomaticNewslettersSubcommand::Delete(args) => {
            delete_by_id(client, format, "/automatic-newsletters", &args.id)
        }
        AutomaticNewslettersSubcommand::Pause(args) => {
            action_by_id(client, format, "/automatic-newsletters", &args.id, "pause")
        }
        AutomaticNewslettersSubcommand::Resume(args) => {
            action_by_id(client, format, "/automatic-newsletters", &args.id, "resume")
        }
        AutomaticNewslettersSubcommand::Validate(args) => {
            let body = json!({ "feed_url": args.feed_url });
            print_response(
                client,
                format,
                Method::POST,
                "/automatic-newsletters/validate",
                QueryParams::default(),
                Body::Json(&body),
            )
        }
    }
}

fn simple_json_resource(
    client: &ApiClient,
    format: OutputFormat,
    path: &str,
    key: &str,
    command: SimpleJsonSubcommand,
) -> Result<()> {
    match command {
        SimpleJsonSubcommand::Get => print_response(
            client,
            format,
            Method::GET,
            path,
            QueryParams::default(),
            Body::Empty,
        ),
        SimpleJsonSubcommand::Update(args) => patch_json(client, format, path, key, args),
    }
}

fn get_by_id(client: &ApiClient, format: OutputFormat, root: &str, id: &str) -> Result<()> {
    print_response(
        client,
        format,
        Method::GET,
        &format!("{root}/{}", segment(id)),
        QueryParams::default(),
        Body::Empty,
    )
}

fn delete_by_id(client: &ApiClient, format: OutputFormat, root: &str, id: &str) -> Result<()> {
    print_response_empty_ok(
        client,
        format,
        Method::DELETE,
        &format!("{root}/{}", segment(id)),
        QueryParams::default(),
    )
}

fn action_by_id(
    client: &ApiClient,
    format: OutputFormat,
    root: &str,
    id: &str,
    action: &str,
) -> Result<()> {
    print_response(
        client,
        format,
        Method::POST,
        &format!("{root}/{}/{}", segment(id), action),
        QueryParams::default(),
        Body::Empty,
    )
}

fn post_json(
    client: &ApiClient,
    format: OutputFormat,
    path: &str,
    key: &str,
    args: JsonBodyArgs,
) -> Result<()> {
    let body = wrap_body(key, json_from_data(args.data, args.data_file)?);
    print_response(
        client,
        format,
        Method::POST,
        path,
        QueryParams::default(),
        Body::Json(&body),
    )
}

fn patch_json(
    client: &ApiClient,
    format: OutputFormat,
    path: &str,
    key: &str,
    args: JsonBodyArgs,
) -> Result<()> {
    let body = wrap_body(key, json_from_data(args.data, args.data_file)?);
    print_response(
        client,
        format,
        Method::PATCH,
        path,
        QueryParams::default(),
        Body::Json(&body),
    )
}

fn patch_json_by_id(
    client: &ApiClient,
    format: OutputFormat,
    root: &str,
    id: &str,
    key: &str,
    args: JsonBodyArgs,
) -> Result<()> {
    let body = wrap_body(key, json_from_data(args.data, args.data_file)?);
    print_response(
        client,
        format,
        Method::PATCH,
        &format!("{root}/{}", segment(id)),
        QueryParams::default(),
        Body::Json(&body),
    )
}

fn print_response(
    client: &ApiClient,
    format: OutputFormat,
    method: Method,
    path: &str,
    query: QueryParams,
    body: Body<'_>,
) -> Result<()> {
    let response = client.request(method, path, &query, body)?;
    print_value(format, &response_json(response))
}

fn print_response_empty_ok(
    client: &ApiClient,
    format: OutputFormat,
    method: Method,
    path: &str,
    query: QueryParams,
) -> Result<()> {
    let response = client.request(method, path, &query, Body::Empty)?;
    print_value(format, &ensure_no_body(response))
}

fn page_query(args: PageArgs) -> QueryParams {
    let mut query = QueryParams::default();
    query.push_opt("page", args.page);
    query.push_opt("per_page", args.per_page);
    query
}

fn wrap_body(key: &str, value: Value) -> Value {
    if value.get(key).is_some() {
        value
    } else {
        json!({ key: value })
    }
}

fn segment(raw: &str) -> String {
    const ENCODE: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    percent_encoding::utf8_percent_encode(raw, ENCODE).to_string()
}

#[allow(dead_code)]
fn _assert_config_roundtrip(_: FileConfig) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_unwrapped_json_body() {
        assert_eq!(
            wrap_body("account", json!({ "name": "Ada" })),
            json!({ "account": { "name": "Ada" } })
        );
    }

    #[test]
    fn leaves_wrapped_json_body_alone() {
        assert_eq!(
            wrap_body("account", json!({ "account": { "name": "Ada" } })),
            json!({ "account": { "name": "Ada" } })
        );
    }

    #[test]
    fn bulk_ids_combine_arguments_and_file_lines() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ids.txt");
        std::fs::write(&path, "nws_2\n\n  nws_3  \n").unwrap();

        let ids = bulk_ids(BulkDeleteArgs {
            ids: vec!["nws_1".to_string()],
            ids_file: Some(path),
        })
        .unwrap();
        assert_eq!(ids, ["nws_1", "nws_2", "nws_3"]);
    }

    #[test]
    fn bulk_ids_reject_an_empty_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ids.txt");
        std::fs::write(&path, "\n").unwrap();

        let error = bulk_ids(BulkDeleteArgs {
            ids: Vec::new(),
            ids_file: Some(path),
        })
        .unwrap_err();
        assert!(error.to_string().contains("at least one ID"));
    }

    #[test]
    fn encodes_path_segments() {
        assert_eq!(segment("tour announcement"), "tour%20announcement");
        assert_eq!(segment("med_1"), "med_1");
        assert_eq!(segment("one/two?"), "one%2Ftwo%3F");
    }

    #[test]
    fn cli_output_flags_override_configured_output() {
        assert_eq!(
            cli_output_format(false, true, false),
            Some(OutputFormat::Json { pretty: false })
        );
        assert_eq!(
            preferred_output_format(Some(OutputPreference::Plain), false),
            OutputFormat::Plain
        );
    }
}
