use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use crate::config::OutputPreference;

#[derive(Debug, Parser)]
#[command(name = "bt", version, about = "BandTools command line interface")]
#[command(
    subcommand_required = true,
    arg_required_else_help = true,
    propagate_version = true
)]
pub struct Cli {
    #[arg(long, global = true, help = "BandTools API token")]
    pub api_token: Option<String>,

    #[arg(
        long,
        global = true,
        hide = true,
        help = "Override the BandTools API base URL"
    )]
    pub api_url: Option<String>,

    #[arg(long, global = true, help = "Path to the BandTools config file")]
    pub config: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        conflicts_with = "compact_json",
        help = "Emit pretty-printed JSON"
    )]
    pub json: bool,

    #[arg(long, global = true, help = "Emit compact JSON")]
    pub compact_json: bool,

    #[arg(
        long,
        global = true,
        conflicts_with_all = ["json", "compact_json"],
        help = "Emit plain text without TUI ornamentation"
    )]
    pub plain: bool,

    #[arg(long, global = true, help = "Disable colour in terminal output")]
    pub no_colour: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(about = "Manage subscribers")]
    Subscribers(SubscribersCommand),
    #[command(about = "Manage the current account")]
    Account(AccountCommand),
    #[command(about = "Manage newsletters")]
    Newsletters(NewslettersCommand),
    #[command(about = "Manage reusable newsletter media")]
    MediaLibrary(MediaLibraryCommand),
    #[command(
        name = "shared-newsletters",
        about = "List newsletters shared with you"
    )]
    SharedNewsletters(SharedNewslettersCommand),
    #[command(name = "automatic-newsletters", about = "Manage automatic newsletters")]
    AutomaticNewsletters(AutomaticNewslettersCommand),
    #[command(about = "Manage webhooks")]
    Webhooks(WebhooksCommand),
    #[command(about = "Manage local bt configuration")]
    Config(ConfigCommand),
    #[command(about = "Generate shell completion scripts")]
    Completions(CompletionsCommand),
}

#[derive(Debug, Args)]
pub struct CompletionsCommand {
    #[arg(value_enum, help = "Shell to generate completions for")]
    pub shell: Shell,
}

#[derive(Debug, Args)]
pub struct PageArgs {
    #[arg(long, help = "1-based page number")]
    pub page: Option<u32>,
    #[arg(long, help = "Items per page")]
    pub per_page: Option<u32>,
}

#[derive(Debug, Args)]
pub struct JsonBodyArgs {
    #[arg(long, help = "JSON request body")]
    pub data: Option<String>,
    #[arg(long, value_name = "PATH", help = "Read JSON request body from a file")]
    pub data_file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct FileArg {
    #[arg(long, value_name = "PATH", help = "File to upload")]
    pub file: PathBuf,
}

#[derive(Debug, Args)]
pub struct IdArg {
    pub id: String,
}

#[derive(Debug, Args)]
pub struct NewsletterIdArg {
    #[arg(value_name = "NEWSLETTER_ID")]
    pub newsletter_id: String,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum SubscriberSort {
    EmailAsc,
    EmailDesc,
    SubscribedRecent,
    SubscribedOldest,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum SubscriberFilter {
    All,
    Confirmed,
    Unconfirmed,
}

#[derive(Debug, Args)]
pub struct SubscribersCommand {
    #[command(subcommand)]
    pub command: SubscribersSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum SubscribersSubcommand {
    #[command(about = "List subscribers")]
    List(SubscribersListArgs),
    #[command(about = "Get a subscriber")]
    Get(IdArg),
    #[command(about = "Add a subscriber")]
    Add(SubscriberAddArgs),
    #[command(about = "Delete a subscriber")]
    Delete(IdArg),
    #[command(name = "delete-all", about = "Delete all subscribers")]
    DeleteAll(DeleteAllSubscribersArgs),
    #[command(name = "bulk-delete", about = "Delete chosen subscribers (up to 500)")]
    BulkDelete(BulkDeleteArgs),
    #[command(about = "List the newsletters a subscriber has received")]
    Deliveries(SubscriberDeliveriesArgs),
    #[command(about = "List subscribe, unsubscribe and removal events")]
    Activity(SubscriberActivityArgs),
    #[command(about = "Export confirmed subscribers as JSON or CSV")]
    Export(SubscriberExportArgs),
    #[command(about = "Manage subscriber imports")]
    Imports(ImportsCommand),
}

#[derive(Debug, Args)]
pub struct SubscribersListArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum, help = "Sort order")]
    pub sort: Option<SubscriberSort>,
    #[arg(long, value_enum, help = "Confirmation status filter")]
    pub filter: Option<SubscriberFilter>,
    #[arg(long, value_name = "TEXT", help = SEARCH_HELP)]
    pub search: Option<String>,
}

const SEARCH_HELP: &str = "Show only rows whose email address contains this text";

#[derive(Debug, Args)]
pub struct SubscriberDeliveriesArgs {
    pub id: String,
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum, help = "Sort order")]
    pub sort: Option<SentSort>,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum SentSort {
    SentDesc,
    SentAsc,
}

#[derive(Debug, Args)]
pub struct SubscriberActivityArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum, help = "Show only one kind of event")]
    pub action: Option<SubscriberAction>,
}

#[derive(Debug, ValueEnum, Clone, Copy)]
pub enum SubscriberAction {
    Subscribed,
    Unsubscribed,
    Removed,
}

impl SubscriberAction {
    pub fn api_value(self) -> &'static str {
        match self {
            Self::Subscribed => "Subscribed",
            Self::Unsubscribed => "Unsubscribed",
            Self::Removed => "Removed",
        }
    }
}

#[derive(Debug, Args)]
pub struct SubscriberExportArgs {
    #[arg(long, value_enum, default_value = "json", help = "Export format")]
    pub format: ExportFormat,
    #[arg(
        long,
        value_name = "PATH",
        help = "Write the export to a file instead of standard output"
    )]
    pub output: Option<PathBuf>,
}

#[derive(Debug, ValueEnum, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Json,
    Csv,
}

#[derive(Debug, Args)]
pub struct SubscriberAddArgs {
    #[arg(long, help = "Email address to add")]
    pub email_address: String,
}

#[derive(Debug, Args)]
pub struct BulkDeleteArgs {
    #[arg(
        value_name = "ID",
        required_unless_present = "ids_file",
        help = "ID to delete (repeat for up to 500)"
    )]
    pub ids: Vec<String>,
    #[arg(long, value_name = "PATH", help = "Read IDs from a file, one per line")]
    pub ids_file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct DeleteAllSubscribersArgs {
    #[arg(long, help = "Required confirmation for deleting all subscribers")]
    pub confirm: bool,
}

#[derive(Debug, Args)]
pub struct ImportsCommand {
    #[command(subcommand)]
    pub command: ImportsSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum ImportsSubcommand {
    #[command(about = "Import subscribers from CSV or JSON")]
    Create(SubscriberImportArgs),
    #[command(
        about = "Get subscriber import status, including rows left out at the subscriber limit"
    )]
    Status(IdArg),
}

#[derive(Debug, Args)]
pub struct SubscriberImportArgs {
    #[arg(long, value_name = "PATH", conflicts_with = "email_address")]
    pub file: Option<PathBuf>,
    #[arg(long = "email-address", value_name = "EMAIL")]
    pub email_address: Vec<String>,
}

#[derive(Debug, Args)]
pub struct AccountCommand {
    #[command(subcommand)]
    pub command: AccountSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum AccountSubcommand {
    #[command(about = "Get the current account")]
    Get,
    #[command(about = "Update the current account")]
    Update(JsonBodyArgs),
    #[command(name = "social-links", about = "Manage account social profile links")]
    SocialLinks(SocialLinksCommand),
    #[command(about = "Manage the account picture")]
    Picture(PictureCommand),
    #[command(about = "Manage app settings")]
    Settings(SettingsCommand),
    #[command(name = "newsletter-settings", about = "Manage newsletter settings")]
    NewsletterSettings(NewsletterSettingsCommand),
    #[command(about = "Manage page themes")]
    Themes(ThemesCommand),
    #[command(about = "Manage page designs")]
    Pages(PagesCommand),
    #[command(name = "confirmation-email", about = "Manage the confirmation email")]
    ConfirmationEmail(ConfirmationEmailCommand),
    #[command(about = "Show plan usage and limits")]
    Usage,
    #[command(about = "Show the subscribe link and embeddable form")]
    Share,
    #[command(name = "send-to", about = "Manage the private SendTo address")]
    SendTo(SendToCommand),
}

#[derive(Debug, Args)]
pub struct SendToCommand {
    #[command(subcommand)]
    pub command: SendToSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum SendToSubcommand {
    #[command(about = "Show the SendTo address and options")]
    Get,
    #[command(about = "Update SendTo options")]
    Update(JsonBodyArgs),
    #[command(about = "Replace the SendTo address with a new one")]
    Regenerate,
}

#[derive(Debug, Args)]
pub struct SocialLinksCommand {
    #[command(subcommand)]
    pub command: SocialLinksSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum SocialLinksSubcommand {
    #[command(about = "List account social profile links")]
    Get,
    #[command(about = "Update account social profile links")]
    Update(Box<SocialLinksUpdateArgs>),
}

#[derive(Debug, Args)]
pub struct SocialLinksUpdateArgs {
    #[arg(long, help = "Bandcamp profile URL")]
    pub bandcamp: Option<String>,
    #[arg(long, help = "Bluesky profile URL")]
    pub bluesky: Option<String>,
    #[arg(long, help = "Facebook profile URL")]
    pub facebook: Option<String>,
    #[arg(long, help = "Instagram profile URL")]
    pub instagram: Option<String>,
    #[arg(long, help = "SoundCloud profile URL")]
    pub soundcloud: Option<String>,
    #[arg(long, help = "Spotify profile URL")]
    pub spotify: Option<String>,
    #[arg(long, help = "TikTok profile URL")]
    pub tiktok: Option<String>,
    #[arg(long, help = "X profile URL")]
    pub x: Option<String>,
    #[arg(long, help = "YouTube profile URL")]
    pub youtube: Option<String>,
    #[arg(long, value_enum, help = "Clear a social profile link")]
    pub clear: Vec<SocialPlatform>,
}

#[derive(Debug, ValueEnum, Clone, Copy, PartialEq, Eq)]
pub enum SocialPlatform {
    Bandcamp,
    Bluesky,
    Facebook,
    Instagram,
    Soundcloud,
    Spotify,
    Tiktok,
    X,
    Youtube,
}

impl SocialPlatform {
    pub fn key(self) -> &'static str {
        match self {
            Self::Bandcamp => "bandcamp",
            Self::Bluesky => "bluesky",
            Self::Facebook => "facebook",
            Self::Instagram => "instagram",
            Self::Soundcloud => "soundcloud",
            Self::Spotify => "spotify",
            Self::Tiktok => "tiktok",
            Self::X => "x",
            Self::Youtube => "youtube",
        }
    }
}

#[derive(Debug, Args)]
pub struct PictureCommand {
    #[command(subcommand)]
    pub command: PictureSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum PictureSubcommand {
    Get,
    Upload(PictureUploadArgs),
    Delete,
}

#[derive(Debug, Args)]
pub struct PictureUploadArgs {
    #[arg(long, value_name = "PATH")]
    pub picture: PathBuf,
}

#[derive(Debug, Args)]
pub struct SettingsCommand {
    #[command(subcommand)]
    pub command: SimpleJsonSubcommand,
}

#[derive(Debug, Args)]
pub struct NewsletterSettingsCommand {
    #[command(subcommand)]
    pub command: SimpleJsonSubcommand,
}

#[derive(Debug, Args)]
pub struct ConfirmationEmailCommand {
    #[command(subcommand)]
    pub command: ConfirmationEmailSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum ConfirmationEmailSubcommand {
    Get,
    Update(JsonBodyArgs),
    #[command(about = "Render unsaved confirmation email changes")]
    Preview(JsonBodyArgs),
}

#[derive(Debug, Subcommand)]
pub enum SimpleJsonSubcommand {
    Get,
    Update(JsonBodyArgs),
}

#[derive(Debug, Args)]
pub struct ThemesCommand {
    #[command(subcommand)]
    pub command: ThemesSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum ThemesSubcommand {
    List(ThemesListArgs),
    Create(JsonBodyArgs),
    Get(IdArg),
    Update(UpdateByIdArgs),
    Delete(IdArg),
}

#[derive(Debug, Args)]
pub struct ThemesListArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum)]
    pub filter: Option<ThemeFilter>,
    #[arg(long, value_enum)]
    pub sort: Option<ThemeSort>,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum ThemeFilter {
    All,
    User,
    System,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum ThemeSort {
    NameAsc,
    NameDesc,
    CreatedAsc,
    CreatedDesc,
}

#[derive(Debug, Args)]
pub struct NewsletterCreateArgs {
    #[command(flatten)]
    pub body: JsonBodyArgs,
    #[arg(
        long,
        value_name = "KEY",
        help = "Idempotency key, so that retrying with the same key and body returns the newsletter already created",
        long_help = "Idempotency key sent as the Idempotency-Key header. Retrying with the same key and body returns the newsletter the first attempt created instead of creating another; a different body with the same key is rejected. Keys use letters, digits, hyphens and underscores, up to 255 characters, such as a UUID, and expire after 24 hours."
    )]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Args)]
pub struct UpdateByIdArgs {
    pub id: String,
    #[command(flatten)]
    pub body: JsonBodyArgs,
}

#[derive(Debug, Args)]
pub struct PagesCommand {
    #[command(subcommand)]
    pub command: PagesSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum PagesSubcommand {
    Archive(PageCommand),
    Subscribe(PageCommand),
    Confirmation(PageCommand),
    Unsubscribe(PageCommand),
}

#[derive(Debug, Args)]
pub struct PageCommand {
    #[command(subcommand)]
    pub command: PageSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum PageSubcommand {
    Get,
    Update(JsonBodyArgs),
    #[command(about = "Render unsaved page design changes")]
    Preview(JsonBodyArgs),
    #[command(name = "upload-background")]
    UploadBackground(BackgroundUploadArgs),
    #[command(name = "delete-background")]
    DeleteBackground,
}

#[derive(Debug, Args)]
pub struct BackgroundUploadArgs {
    #[arg(long, value_name = "PATH")]
    pub background_image: PathBuf,
}

#[derive(Debug, Args)]
pub struct NewslettersCommand {
    #[command(subcommand)]
    pub command: NewslettersSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum NewslettersSubcommand {
    List(NewslettersListArgs),
    Create(NewsletterCreateArgs),
    Get(IdArg),
    Update(UpdateByIdArgs),
    #[command(about = "Delete a draft, unless someone else is editing it")]
    Delete(IdArg),
    Archive(IdArg),
    Unarchive(IdArg),
    Duplicate(IdArg),
    Preview(IdArg),
    #[command(about = "Submit a newsletter for assessment and delivery on approval")]
    Send(IdArg),
    #[command(name = "send-to-new-subscribers")]
    SendToNewSubscribers(IdArg),
    Pin(IdArg),
    Unpin(IdArg),
    Schedule(ScheduleArgs),
    #[command(name = "cancel-schedule")]
    CancelSchedule(IdArg),
    #[command(about = "Appeal the review decision for a rejected newsletter")]
    Appeal(IdArg),
    #[command(about = "Return a newsletter awaiting review to drafts")]
    Withdraw(IdArg),
    #[command(about = "List the recipients of a sent newsletter")]
    Deliveries(NewsletterDeliveriesArgs),
    #[command(
        name = "render-preview",
        about = "Render unsaved subject and message HTML without saving"
    )]
    RenderPreview(JsonBodyArgs),
    #[command(
        name = "delete-drafts",
        about = "Delete all unscheduled drafts except those someone else is editing"
    )]
    DeleteDrafts(DeleteDraftsArgs),
    #[command(
        name = "bulk-delete",
        about = "Delete chosen drafts (up to 500) except those someone else is editing"
    )]
    BulkDelete(BulkDeleteArgs),
    Collaborators(CollaboratorsCommand),
    Lock(LockCommand),
    Attachments(AttachmentsCommand),
}

#[derive(Debug, Args)]
pub struct NewslettersListArgs {
    #[arg(long, value_enum)]
    pub status: NewsletterStatus,
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, help = "Sort order, such as updated_desc or sent_desc")]
    pub sort: Option<String>,
    #[arg(long, help = "List only newsletters shown in the public archive")]
    pub archived: bool,
    #[arg(long, help = "List only held newsletters whose review is still open")]
    pub open_review: bool,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum NewsletterStatus {
    Draft,
    Sent,
    Scheduled,
    Held,
}

#[derive(Debug, Args)]
pub struct NewsletterDeliveriesArgs {
    pub id: String,
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum, help = "Show only one delivery status")]
    pub filter: Option<DeliveryFilter>,
    #[arg(long, value_name = "TEXT", help = SEARCH_HELP)]
    pub search: Option<String>,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum DeliveryFilter {
    All,
    Queued,
    Delivered,
    TemporaryFail,
    PermanentFail,
}

#[derive(Debug, Args)]
pub struct DeleteDraftsArgs {
    #[arg(long, help = "Required confirmation for deleting all drafts")]
    pub confirm: bool,
}

#[derive(Debug, Args)]
pub struct ScheduleArgs {
    pub id: String,
    #[arg(long)]
    pub scheduled_for: String,
}

#[derive(Debug, Args)]
pub struct CollaboratorsCommand {
    #[command(subcommand)]
    pub command: CollaboratorsSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum CollaboratorsSubcommand {
    List(CollaboratorsListArgs),
    Invite(CollaboratorInviteArgs),
    #[command(about = "Resend a pending invitation")]
    Resend(CollaboratorRevokeArgs),
    Revoke(CollaboratorRevokeArgs),
}

#[derive(Debug, Args)]
pub struct CollaboratorsListArgs {
    #[arg(value_name = "NEWSLETTER_ID")]
    pub newsletter_id: String,
    #[arg(long, value_enum, help = "Sort order")]
    pub sort: Option<CollaboratorSort>,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum CollaboratorSort {
    NameAsc,
    NameDesc,
    EmailAsc,
    EmailDesc,
}

#[derive(Debug, Args)]
pub struct CollaboratorInviteArgs {
    #[arg(value_name = "NEWSLETTER_ID")]
    pub newsletter_id: String,
    #[arg(long)]
    pub email_address: String,
}

#[derive(Debug, Args)]
pub struct CollaboratorRevokeArgs {
    #[arg(value_name = "NEWSLETTER_ID")]
    pub newsletter_id: String,
    pub id: u64,
}

#[derive(Debug, Args)]
pub struct LockCommand {
    #[command(subcommand)]
    pub command: LockSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum LockSubcommand {
    Acquire(NewsletterIdArg),
    Release(NewsletterIdArg),
    Heartbeat(NewsletterIdArg),
}

#[derive(Debug, Args)]
pub struct AttachmentsCommand {
    #[command(subcommand)]
    pub command: AttachmentsSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum AttachmentsSubcommand {
    Upload(AttachmentUploadArgs),
}

#[derive(Debug, Args)]
pub struct AttachmentUploadArgs {
    #[arg(long, value_name = "PATH", help = "File to upload")]
    pub file: PathBuf,
    #[arg(
        long,
        value_name = "MIME_TYPE",
        help = "Override the inferred content type"
    )]
    pub content_type: Option<String>,
}

#[derive(Debug, Args)]
pub struct MediaLibraryCommand {
    #[command(subcommand)]
    pub command: MediaLibrarySubcommand,
}

#[derive(Debug, Subcommand)]
pub enum MediaLibrarySubcommand {
    #[command(about = "List active or removed media items")]
    List(MediaListArgs),
    #[command(about = "Get or poll a media item")]
    Get(IdArg),
    #[command(about = "Upload a file to the media library")]
    Upload(MediaUploadArgs),
    #[command(about = "Enrol an owned newsletter attachment")]
    Enrol(JsonBodyArgs),
    #[command(about = "List tags and their item counts")]
    Tags,
    #[command(about = "Show the account's storage allowance and usage")]
    Storage,
    #[command(about = "Replace tags using the item's current lock version")]
    UpdateTags(UpdateByIdArgs),
    #[command(about = "Move a media item to Removed")]
    Remove(IdArg),
    #[command(about = "Get the original's storage URL")]
    DownloadUrl(IdArg),
    #[command(about = "Get the storage URL for viewing the original inline")]
    PreviewUrl(IdArg),
    #[command(about = "Save the item's WebP thumbnail or video poster")]
    Thumbnail(MediaThumbnailArgs),
    #[command(about = "Check whether files are already in the library")]
    Duplicates(MediaDuplicatesArgs),
    #[command(about = "Restore a removed media item")]
    Restore(IdArg),
    #[command(about = "Request permanent deletion of an eligible removed item")]
    Purge(IdArg),
    #[command(about = "Get or poll a permanent deletion operation")]
    Deletion(IdArg),
}

#[derive(Debug, Args)]
pub struct MediaListArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum)]
    pub status: Option<MediaStatus>,
    #[arg(long = "type", value_enum)]
    pub media_type: Option<MediaType>,
    #[arg(long, value_enum)]
    pub sort: Option<MediaSort>,
    #[arg(
        long = "tag",
        help = "Match this tag (repeat to require multiple tags)"
    )]
    pub tags: Vec<String>,
    #[arg(long, conflicts_with = "tags", help = "List only items without tags")]
    pub untagged: bool,
}

#[derive(Debug, Args)]
pub struct MediaThumbnailArgs {
    pub id: String,
    #[arg(long, value_name = "PATH", help = "File to write the WebP image to")]
    pub output: PathBuf,
}

#[derive(Debug, Args)]
pub struct MediaDuplicatesArgs {
    #[arg(
        long = "file",
        value_name = "PATH",
        conflicts_with_all = ["data", "data_file"],
        help = "Local file to check (repeat for up to 40 files)"
    )]
    pub files: Vec<PathBuf>,
    #[command(flatten)]
    pub body: JsonBodyArgs,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum MediaStatus {
    Active,
    Removed,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum MediaType {
    All,
    Image,
    Audio,
    Video,
    Document,
}

#[derive(Debug, ValueEnum, Clone)]
#[value(rename_all = "snake_case")]
pub enum MediaSort {
    CreatedAsc,
    CreatedDesc,
    NameAsc,
    NameDesc,
    SizeAsc,
    SizeDesc,
}

#[derive(Debug, Args)]
pub struct MediaUploadArgs {
    #[command(flatten)]
    pub upload: AttachmentUploadArgs,
    #[arg(long = "tag", help = "Add a tag (repeat to add multiple tags)")]
    pub tags: Vec<String>,
    #[arg(long, value_enum, help = "Choose inline or queued completion")]
    pub mode: Option<MediaUploadMode>,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum MediaUploadMode {
    Inline,
    Batch,
}

#[derive(Debug, Args)]
pub struct SharedNewslettersCommand {
    #[command(subcommand)]
    pub command: SharedNewslettersSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum SharedNewslettersSubcommand {
    List(SharedNewslettersListArgs),
}

#[derive(Debug, Args)]
pub struct SharedNewslettersListArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long)]
    pub sort: Option<String>,
}

#[derive(Debug, Args)]
pub struct WebhooksCommand {
    #[command(subcommand)]
    pub command: WebhooksSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum WebhooksSubcommand {
    List(WebhooksListArgs),
    Create(JsonBodyArgs),
    Get(IdArg),
    Update(UpdateByIdArgs),
    Delete(IdArg),
    #[command(name = "rotate-signing-secret")]
    RotateSigningSecret(IdArg),
}

#[derive(Debug, Args)]
pub struct WebhooksListArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum, help = "Sort order")]
    pub sort: Option<NameCreatedSort>,
}

#[derive(Debug, Args)]
pub struct AutomaticNewslettersCommand {
    #[command(subcommand)]
    pub command: AutomaticNewslettersSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum AutomaticNewslettersSubcommand {
    List(AutomaticNewslettersListArgs),
    Create(JsonBodyArgs),
    Get(IdArg),
    Update(UpdateByIdArgs),
    Delete(IdArg),
    Pause(IdArg),
    Resume(IdArg),
    Validate(FeedValidateArgs),
}

#[derive(Debug, Args)]
pub struct AutomaticNewslettersListArgs {
    #[command(flatten)]
    pub page: PageArgs,
    #[arg(long, value_enum, help = "Sort order")]
    pub sort: Option<NameCreatedSort>,
}

#[derive(Debug, ValueEnum, Clone)]
pub enum NameCreatedSort {
    NameAsc,
    NameDesc,
    CreatedAsc,
    CreatedDesc,
}

#[derive(Debug, Args)]
pub struct FeedValidateArgs {
    #[arg(long)]
    pub feed_url: String,
}

#[derive(Debug, Args)]
pub struct ConfigCommand {
    #[command(subcommand)]
    pub command: ConfigSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum ConfigSubcommand {
    #[command(about = "Show the resolved config path")]
    Path,
    #[command(about = "Show local config values without revealing token")]
    Show,
    #[command(about = "Set api_token in the local config file")]
    SetToken { api_token: String },
    #[command(about = "Set api_url in the local config file")]
    SetApiUrl { api_url: String },
    #[command(about = "Set preferred response output in the local config file")]
    SetOutput { output: ConfigOutput },
    #[command(about = "Clear api_token, api_url, or output from the local config file")]
    Unset { key: ConfigKey },
}

#[derive(Debug, ValueEnum, Clone)]
pub enum ConfigKey {
    ApiToken,
    ApiUrl,
    Output,
}

#[derive(Debug, ValueEnum, Clone, Copy)]
pub enum ConfigOutput {
    Tui,
    Plain,
    Json,
    CompactJson,
}

impl From<ConfigOutput> for OutputPreference {
    fn from(output: ConfigOutput) -> Self {
        match output {
            ConfigOutput::Tui => Self::Tui,
            ConfigOutput::Plain => Self::Plain,
            ConfigOutput::Json => Self::Json,
            ConfigOutput::CompactJson => Self::CompactJson,
        }
    }
}

pub fn value_enum_string<T: ValueEnum + Clone>(value: &T) -> String {
    value
        .to_possible_value()
        .unwrap()
        .get_name()
        .replace('-', "_")
}
