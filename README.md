# BandTools CLI

[![CI](https://github.com/bandtools-app/bandtools-cli/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/bandtools-app/bandtools-cli/actions/workflows/ci.yml)

`bt` is a Rust command line interface for the BandTools REST API.

The command layout is organised into resource groups and commands:

```sh
bt subscribers list
bt subscribers add --email-address fan@example.com
bt newsletters list --status draft
bt newsletters duplicate newsletter123
bt newsletters send-to-new-subscribers newsletter123
bt newsletters attachments upload --file poster.jpg
bt newsletters archive newsletter123
bt newsletters unarchive newsletter123
bt newsletters pin newsletter123
bt newsletters unpin newsletter123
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

When updating a shared newsletter draft as a collaborator, include the
`lock_version` returned by `newsletters get`. Owners may omit it:

```sh
bt newsletters update newsletter123 --data '{"subject":"Updated","lock_version":7}'
```

Newsletter attachments support PDF, JPEG, PNG, GIF, WebP, MP3, MP4, and MPEG
video files up to 20 MiB. The content type is inferred from the filename; pass
`--content-type audio/mp4` for MP4 audio or a file without a recognised
extension. Uploads allow up to 120 seconds by default.

```sh
bt newsletters attachments upload --file track.bin --content-type audio/mp4
```

## Sending and Moderation

`bt newsletters send` submits a newsletter for assessment. Use
`bt newsletters get` to read `moderation_status` and `held_reason`. The
`newsletter.sent` webhook fires on approval for an initial send.
`bt account get` reports `sending_paused` and `sending_paused_since`.

API errors on stderr include the machine-readable code when available. For
example, creating a subscriber can return `sending_paused` or
`confirmation_limit_reached` when a confirmation email is required.

## Media Library

The media library is available on every plan. Uploads share the same
allowlist, 20 MiB file limit, and plan storage allowance as newsletter
attachments. JSON enrolment reuses an existing owned attachment’s reservation.

```sh
bt media-library list --status active --type image --sort name_asc --tag live --tag press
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

`download-url` returns the original’s storage URL in `data.url`. Fetch it
separately without the BandTools bearer token. Private storage URLs expire
after five minutes.

```sh
bt --json media-library download-url med_123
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
