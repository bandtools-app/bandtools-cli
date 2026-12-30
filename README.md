# BandTools CLI

[![CI](https://github.com/bandtools-app/bandtools-cli/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/bandtools-app/bandtools-cli/actions/workflows/ci.yml)

`bt` is a Rust command line interface for the BandTools REST API.

The command layout is organised into resource groups and commands:

```sh
bt subscribers list
bt subscribers add --email-address fan@example.com
bt newsletters list --status draft
bt newsletters duplicate NL_7f476d6ca03e42afb91b7e6cca82a04a
bt newsletters send-to-new-subscribers NL_7f476d6ca03e42afb91b7e6cca82a04a
bt newsletters attachments upload --file poster.jpg
bt newsletters archive NL_7f476d6ca03e42afb91b7e6cca82a04a
bt newsletters unarchive NL_7f476d6ca03e42afb91b7e6cca82a04a
bt newsletters pin NL_7f476d6ca03e42afb91b7e6cca82a04a
bt newsletters unpin NL_7f476d6ca03e42afb91b7e6cca82a04a
bt media-library list --type image --tag press
bt media-library storage
bt webhooks list
bt webhooks create --data '{"name":"Production sync","url":"https://hooks.example.com/bandtools","event_types":["newsletter.sent"]}'
bt account get
bt account social-links update --instagram https://instagram.example.com/artist --clear x
bt --plain account get
```

## Installation

Install the latest macOS or Linux release:

```sh
curl -fsSL https://raw.githubusercontent.com/bandtools-app/bandtools-cli/main/scripts/install.sh | sh
```

The installer detects your operating system and CPU architecture, downloads
the matching GitHub release asset, and installs `bt` into `/usr/local/bin` when
it is writable, otherwise `~/.local/bin`.

Customise the install with environment variables:

```sh
BT_INSTALL_DIR="$HOME/bin" sh scripts/install.sh
BT_INSTALL_VERSION="v0.4.0" sh scripts/install.sh
```

Build from this repository:

```sh
cargo build --release
```

The executable is named `bt` and will be written to `target/release/bt`.

## Authentication and Configuration

API tokens can be supplied in three ways. Later entries in this list are lower
priority:

1. `--api-token TOKEN`
2. `BANDTOOLS_API_TOKEN` or `BT_API_TOKEN`
3. `api_token` in the config file

The default config file is:

```text
~/.config/bandtools/config.toml
```

Use `--config PATH`, `BANDTOOLS_CONFIG`, or `BT_CONFIG` to choose another file.

Config helpers:

```sh
bt config path
bt config set-token TOKEN
bt config set-api-url http://localhost:3000/api/v1
bt config set-output plain
bt config show
bt config unset api-token
```

The production API URL defaults to `https://bandtools.app/api/v1`. A hidden
global `--api-url URL` option and `BANDTOOLS_API_URL` or `BT_API_URL`
environment variables are available for non-production test environments.

## JSON Bodies

Commands that send structured request bodies accept either inline JSON or a
file:

```sh
bt account update --data '{"name":"New Artist Name"}'
bt account social-links update --bandcamp https://artist.example.com --youtube https://youtube.example.com/@artist
bt newsletters create --data-file newsletter.json
```

For resource-specific wrappers such as `account`, `settings`, `theme`, and
`automatic_newsletter`, `bt` accepts either the wrapped API shape or the
unwrapped object and wraps it automatically.

Newsletter creation accepts `scheduled_for` when the account has the
scheduling feature. The time must be in the future, on a whole hour, and within
32 days. Attachment references in `message` must use the opaque id returned by
the attachment upload command or a ready media item. The API accepts neutral
`<attachment id="att_…"></attachment>` references and stores and returns
`<h1>` headings as `<h2>`.

To retry a newsletter create safely after a timeout or connection failure,
pass `--idempotency-key` and reuse the same key and body on every attempt. The
API returns the newsletter the first attempt created instead of creating
another. Keys use letters, digits, hyphens and underscores (up to 255
characters, such as a UUID) and expire after 24 hours. Reusing a key with a
different body fails with `422 validation_failed`.

```sh
key=$(uuidgen)
bt newsletters create --idempotency-key "$key" --data-file newsletter.json ||
  bt newsletters create --idempotency-key "$key" --data-file newsletter.json
```

Newsletter commands take the newsletter’s permanent ID, such as
`NL_7f476d6ca03e42afb91b7e6cca82a04a`. Copy it exactly as `bt` shows it, including
its upper and lower case letters. It stays the same when the subject changes.
Duplicating a newsletter creates a new ID.

When updating a shared newsletter draft as a collaborator, include the
`lock_version` returned by `newsletters get`. Owners may omit it:

```sh
bt newsletters update NL_7f476d6ca03e42afb91b7e6cca82a04a --data '{"subject":"Updated","lock_version":7}'
```

Newsletter attachments support PDF, JPEG, PNG, GIF, WebP, MP3, MP4, and MPEG
video files up to 20 MiB. The content type is inferred from the filename; pass
`--content-type audio/mp4` for MP4 audio or a file without a recognised
extension. Uploads allow up to 120 seconds by default.

```sh
bt newsletters attachments upload --file track.bin --content-type audio/mp4
```

Page designs and the confirmation email can be previewed before saving. Pass
the same body as the corresponding update; the rendered HTML is returned in
`data.html`. Newsletter content can be rendered the same way without saving or
emailing it:

```sh
bt account pages subscribe preview --data '{"content":"<p>Join us.</p>"}'
bt account confirmation-email preview --data '{"subject":"Please confirm"}'
bt newsletters render-preview --data '{"subject":"Spring tour","message":"<p>Tickets on sale.</p>"}'
```

## Subscribers

Search subscribers by email address, list the newsletters a subscriber has
received, and review subscribe, unsubscribe and removal events:

```sh
bt subscribers list --search example.com
bt subscribers deliveries sub_123 --sort sent-asc
bt subscribers activity --action unsubscribed
```

Check an import with `bt subscribers imports status`. Once it has completed,
`left_out_rows_count` gives the number of rows left unprocessed because the list
reached its subscriber limit. These are separate from `skipped_count`, which
counts addresses such as duplicates.

```sh
bt subscribers imports status import123
```

Export confirmed subscribers as JSON or CSV. JSON is rendered like any other
response unless `--output` is given; CSV is written to standard output as is.
Exports are limited to three per account per hour.

```sh
bt subscribers export
bt subscribers export --format csv --output subscribers.csv
```

Remove chosen subscribers by their IDs (each subscriber’s
`email_address_hash`). Pass the IDs as arguments or, for longer lists, with
`--ids-file` (one per line). Up to 500 IDs are accepted per request, and IDs
not on the list are reported in `not_found`. Bulk deletion is limited to 30
requests per credential per hour.

```sh
bt subscribers bulk-delete c3f9b6… a81d0e…
bt subscribers bulk-delete --ids-file unsubscribed.txt
```

## Account

To recognise an account, store the permanent `account_id` shown by
`bt account get`, such as `acct_3f9c1b7e2a5d4c8096e1f0a7b2d43c58`. It never changes
and is never given to another account. Don’t use `id` for this: it is the same
as `username`, which can change and then be taken by another account.

```sh
bt --json account get | jq -r .data.account_id
```

`bt account usage` shows the month’s newsletter count, subscriber and storage
usage, and plan limits. `bt account share` returns the public subscribe URL and
the embeddable form HTML.

The SendTo commands manage the private address that creates newsletters from
email. They need the `newsletter_from_email` feature and a read/write token.
Regenerating the address stops mail to the old one from creating newsletters.

```sh
bt account send-to get
bt account send-to update --data '{"send_to_public":true,"send_to_reply_to_enabled":false}'
bt account send-to regenerate
```

## Sending and Moderation

`bt newsletters list` and `bt shared-newsletters list` always show newsletter
IDs in full, leaving out other columns if the terminal is too narrow. Add
`--json` to see every field, including `lock`, which gives the current editor
and when their lock expires, or null if nobody is editing.

`bt newsletters send` submits a newsletter for assessment. Use
`bt newsletters get` to read `moderation_status` and `held_reason`. The
`newsletter.sent` webhook fires on approval for an initial send.
`bt account get` reports `sending_paused` and `sending_paused_since`.

List newsletters held for review with `--status held`, and add `--open-review`
to show only those whose review is still open. A rejected newsletter can be
appealed, and one awaiting review can be withdrawn back to drafts. Either
command reports a `409 conflict` when the action is not available.

```sh
bt newsletters list --status held --open-review
bt newsletters appeal NL_7f476d6ca03e42afb91b7e6cca82a04a
bt newsletters withdraw NL_7f476d6ca03e42afb91b7e6cca82a04a
```

Other listing options include `--archived` for newsletters shown in the public
archive and `--sort updated_desc` for drafts by when they were last saved. List
a sent newsletter’s recipients with `deliveries`, filtering by delivery status
or searching by email address. `meta.counts` gives the count for each status.

```sh
bt newsletters list --status sent --archived --per-page 1
bt newsletters list --status draft --sort updated_desc
bt newsletters deliveries NL_7f476d6ca03e42afb91b7e6cca82a04a --filter permanent-fail --search example.com
```

Resend a pending collaborator invitation with
`bt newsletters collaborators resend NL_7f476d6ca03e42afb91b7e6cca82a04a 7`.

Deleting drafts keeps any that someone else is editing; your own editing lock
does not prevent deletion. `bt newsletters delete` reports `409 locked` for such
a draft. Delete every unscheduled draft at once with
`bt newsletters delete-drafts --confirm`, which lists the `id` and `subject` of
each draft it kept in `locked`. This is limited to three requests per credential
per hour.

To delete chosen drafts, pass up to 500 newsletter IDs, as arguments or with
`--ids-file`. Scheduled and sent newsletters and drafts someone else is editing
are kept and reported in `skipped`; the drafts being edited are also listed in
`locked`. IDs that are not yours or no longer exist are reported in `not_found`.
This is limited to 30 requests per credential per hour.

```sh
bt newsletters bulk-delete NL_7f476d6ca03e42afb91b7e6cca82a04a \
  NL_0c5d9e3b7a1f4826b0e4d8c26f91a35e
```

The default and `--plain` views show only how many items each list contains. Add
`--json` to see which drafts were kept:

```sh
bt --json newsletters delete-drafts --confirm
```

API errors on stderr include the machine-readable code when available. For
example, creating a subscriber can return `sending_paused` or
`confirmation_limit_reached` when a confirmation email is required.
Confirmation emails are queued, so they may take a while to arrive.

Each account can request five confirmation emails an hour, and ten in 24 hours,
for the same address. Web additions, API requests and imports all count. New
accounts also have a daily allowance. At either limit the subscriber isn't
added. Wait for the number of seconds shown as `Retry-After`
before trying again.

For `rate_limited` errors, `Retry-After` is the shortest time to wait. Most
limits last an hour, so wait longer after each further 429. Stop using a token
as soon as it returns a 401. After 600 failed authentications in an hour, the
API refuses requests from your IP address with a 429 for up to an hour, even
those with a valid token.

## Media Library

The media library is available on every plan. Uploads share the same
allowlist, 20 MiB file limit, and plan storage allowance as newsletter
attachments. JSON enrolment reuses an existing owned attachment’s reservation.

```sh
bt media-library list --status active --type image --sort name_asc --tag live --tag press
bt media-library list --untagged
bt media-library tags
bt media-library storage
bt media-library upload --file poster.jpg --tag press --mode batch
bt media-library enrol --data '{"attachment_id":"att_123","tags":["press"]}'
bt media-library get med_123
bt media-library update-tags med_123 --data '{"tags":["press"],"lock_version":2}'
```

Repeat `--tag` to match all selected tags when listing. Unknown tags appear in
`meta.pagination.unknown_tags` in JSON output. Replacing tags requires the
current `lock_version`. Use an empty array to clear the tags.

Batch uploads return an item to poll. Use `media-library get` with its ID
until its state is `ready` or `failed`. A 503 with a `Location` is printed with
that header and any `Retry-After` value. Wait and poll the item at that location
before resubmitting the file.

Before uploading, check whether files are already in the library. `bt`
calculates each file’s checksum, size and content type locally and sends only
those. Each result pairs a local file with the matching item, if any. You can
also pass the API’s request body with `--data`.

```sh
bt media-library duplicates --file poster.jpg --file track.mp3
```

`download-url` and `preview-url` return the original’s storage URL in
`data.url`. Fetch it separately without the BandTools bearer token. Private
storage URLs expire after five minutes. `thumbnail` saves the item’s WebP
thumbnail, or video poster, to a file.

```sh
bt --json media-library download-url med_123
bt --json media-library preview-url med_123
bt media-library thumbnail med_123 --output thumbnail.webp
bt media-library remove med_123
bt media-library restore med_123
```

Removing an item retains the file and its tags. To request permanent deletion
of an eligible removed item, run `bt media-library purge med_123`, then poll
its returned operation ID with `bt media-library deletion mpr_123` until it
completes.

## Output

By default, `bt` renders API responses as terminal-friendly tables and panels.
Use `--json` when you need pretty-printed JSON:

```sh
bt subscribers list
bt --json subscribers list
```

Use `--compact-json` when scripts or piping need raw compact JSON:

```sh
bt --compact-json subscribers list
```

Use `--plain` when you want text output without TUI borders, logo, or colour:

```sh
bt --plain subscribers list
```

To make an output mode persist across requests and sessions, store it in the
config file:

```sh
bt config set-output plain
bt config set-output json
bt config set-output compact-json
bt config set-output tui
```

Per-command output flags such as `--plain`, `--json`, and `--compact-json`
override the configured preference for that invocation.

Terminal output uses colour when stdout is an interactive terminal. Use
`--no-colour` to keep the table layout but suppress ANSI colour:

```sh
bt --no-colour newsletters list --status draft
```

The standard `NO_COLOR` environment variable is also respected.

## Shell Completions

Generate shell completion scripts with the `completions` command:

```sh
bt completions zsh
bt completions bash
bt completions fish
```

The command writes the script to stdout so you can install it for your shell.
For example, with zsh:

```sh
mkdir -p ~/.zfunc
bt completions zsh > ~/.zfunc/_bt
```

## Command Help

Every command group and command supports built-in help:

```sh
bt --help
bt subscribers --help
bt subscribers list --help
bt newsletters schedule --help
```

## Testing

Run the full test suite:

```sh
cargo test
```

The tests include parser/help coverage, config behaviour, request construction,
authorisation header precedence, and mock HTTP API calls.

## Copyright

Copyright (c) 2026 BandTools Ltd.

This project is licensed under the MIT licence. See [LICENSE](LICENSE).
