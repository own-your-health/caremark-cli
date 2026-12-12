//! The commands.

use clap::{CommandFactory, Parser};
use pk_cli_config::profile::command::{run_without_adopt, update_in, Change, DropEntry, ProfileHost};
use pk_cli_config::profile::leftovers::{Leftover, Leftovers, LeftoversArgs};
use pk_cli_config::profile::{Profiles, StoredProfile};
use pk_cli_config::ConfigStore;
use pk_cli_core::info::{AuthInfo, CliInfo};
use pk_cli_core::{output, CliError};
use pk_cli_selfupdate::Updater;
use pk_med_records::{refuse_profile, require_profile, EarlierSignIns};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::cli::*;

const REPO: &str = "own-your-health/caremark-cli";
/// `info`'s profiles: health-records/v1.
pub const PROFILES: &[&str] = &[pk_med_records::PROFILE];

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    /// The member-site logins, one per account (`caremark profiles add
    /// <NAME>`).
    #[serde(default, skip_serializing_if = "Profiles::is_empty")]
    pub profiles: Profiles,
}

struct Ctx<'a> {
    cli: &'a Cli,
    store: ConfigStore,
}

impl Ctx<'_> {
    fn json(&self) -> bool {
        self.cli.common.json
    }

    fn note(&self, msg: &str) {
        if !self.cli.common.quiet {
            eprintln!("{msg}");
        }
    }

    fn profiles(&self) -> Result<Profiles, CliError> {
        configured(&self.store)
    }

    fn profile(&self) -> Result<StoredProfile, CliError> {
        profile_of(self.cli, &self.profiles()?)
    }

    /// For a command that uses no one profile's sign-in: `--profile` is exit 2.
    fn no_profile(&self, command: &str) -> Result<(), CliError> {
        refuse_profile(self.cli.profile.profile.as_deref(), BIN, command)
    }
}

/// The login `--profile` names, which must be configured: exit 2 otherwise,
/// before any keychain read or request.
pub(crate) fn profile_of(cli: &Cli, configured: &Profiles) -> Result<StoredProfile, CliError> {
    let given = cli.profile.profile.as_deref();
    require_profile(given, configured, BIN, EarlierSignIns::Never)
}

/// Now as RFC 3339 UTC, to the second.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    pk_cli_core::dates::fmt_rfc3339(secs)
}

pub fn main() {
    // A reader that closes the pipe early (`caremark api ... | head`) ends
    // the process quietly, as it does any Unix tool, instead of a panic in
    // println!.
    #[cfg(unix)]
    // SAFETY: called first, before any thread starts; it only resets the
    // disposition Rust's runtime set for SIGPIPE back to the default.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        std::process::exit(output::fail(&e, cli.common.json));
    }
}

pub fn run(cli: &Cli) -> Result<(), CliError> {
    let ctx = Ctx {
        cli,
        store: ConfigStore::new(BIN).with_override(cli.config.clone()),
    };
    match &cli.command {
        Command::Auth(AuthCmd::Reset { force }) => {
            ctx.no_profile("auth reset")?;
            crate::auth::reset(
                *force,
                cli.common.interactive(),
                cli.common.json,
                cli.common.quiet,
                || ctx.profiles(),
            )
        }
        Command::Auth(cmd) => auth(&ctx, cmd),
        Command::Config(cmd) => {
            ctx.no_profile("config")?;
            config(&ctx, cmd)
        }
        Command::Profiles(cmd) => {
            ctx.no_profile("profiles")?;
            run_without_adopt(cmd, &Host(&ctx.store), &cli.common)
        }
        Command::Patients(PatientsCmd::Label(args)) => {
            // No request and no secret: the members are in the config.
            let profile = ctx.profile()?;
            let stdout = std::io::stdout();
            crate::labels::run(cli, &ctx.store, &profile, args, &mut stdout.lock())
        }
        Command::Patients(_) | Command::Rx(_) | Command::Costs(_) | Command::Records(_) | Command::Api(_) => site(&ctx),
        Command::SelfUpdate(args) => {
            ctx.no_profile("self-update")?;
            Updater {
                repo: REPO.into(),
                binary: BIN.into(),
                target: env!("BUILD_TARGET").into(),
                current: env!("CARGO_PKG_VERSION").into(),
            }
            .run(args, cli.common.json, cli.common.quiet)
        }
        Command::Completions { shell } => {
            ctx.no_profile("completions")?;
            clap_complete::generate(*shell, &mut Cli::command(), BIN, &mut std::io::stdout());
            Ok(())
        }
        Command::Info => {
            ctx.no_profile("info")?;
            output::json(&info());
            Ok(())
        }
    }
}

/// `info --json` (cli-info/v1).
pub fn info() -> serde_json::Value {
    let info = CliInfo::new(
        BIN,
        env!("CARGO_PKG_VERSION"),
        &format!("https://github.com/{REPO}"),
        // Every record command signs in (medical-common DESIGN.md §1.1),
        // so a records store passes --profile.
        AuthInfo {
            required: true,
            method: "browser-session".into(),
            login_hint: Some(format!("{BIN} auth login --browser --profile <NAME>")),
        },
        &[
            "profiles",
            "patients",
            "rx",
            "costs",
            "records",
            "api",
            // The login commands take --profile.
            pk_med_records::LOGIN_PROFILES,
            pk_med_records::PATIENT_LABELS,
        ],
    )
    .with_profiles(PROFILES);
    serde_json::to_value(&info).expect("CliInfo serializes")
}

// ------------------------------------------------------------------ auth

fn auth(ctx: &Ctx, cmd: &AuthCmd) -> Result<(), CliError> {
    let quiet = ctx.cli.common.quiet;
    let profile = ctx.profile()?;
    match cmd {
        AuthCmd::Login(args) => crate::auth::login(args, &profile, ctx.json(), quiet, || ctx.profiles()),
        AuthCmd::Status => crate::auth::status(&profile, ctx.json(), quiet),
        AuthCmd::Logout => crate::auth::logout(&profile, ctx.json(), quiet),
        AuthCmd::Reset { .. } => unreachable!("run() handles auth reset"),
    }
}

// -------------------------------------------------------------- profiles

/// The profiles in the config as it is now.
pub(crate) fn configured(store: &ConfigStore) -> Result<Profiles, CliError> {
    Ok(store.load::<Config>()?.profiles)
}

/// What caremark keeps for a profile beside its config entry: the vault entry
/// and the browser profile, under its storage name.
struct Host<'a>(&'a ConfigStore);

impl ProfileHost for Host<'_> {
    type Help = Help;
    fn bin(&self) -> &str {
        BIN
    }
    fn load(&self) -> Result<Profiles, CliError> {
        configured(self.0)
    }
    fn save(&self, profiles: &Profiles) -> Result<(), CliError> {
        self.update(&mut |now| {
            *now = profiles.clone();
            Ok(())
        })
    }
    fn update(&self, change: Change<'_>) -> Result<(), CliError> {
        update_in(self.0, |cfg: &mut Config| &mut cfg.profiles, change)
    }
    fn remove_data(&self, gone: &StoredProfile, drop_entry: DropEntry<'_>) -> Result<(), CliError> {
        crate::auth::remove_login(gone, drop_entry)
    }
    fn leftovers(&self, args: &LeftoversArgs, found: &mut Leftovers) -> Result<(), CliError> {
        crate::auth::leftovers(args, found)
    }
    fn remove_leftover(&self, left: &Leftover) -> Result<(), CliError> {
        crate::auth::remove_leftover(left)
    }
}

// ---------------------------------------------------------------- config

fn config(ctx: &Ctx, cmd: &ConfigCmd) -> Result<(), CliError> {
    match cmd {
        ConfigCmd::Path => {
            let path = ctx.store.path()?;
            if ctx.json() {
                output::json(&json!({ "schema": "config-path/v1", "path": path.display().to_string() }));
            } else {
                println!("{}", path.display());
            }
            Ok(())
        }
        ConfigCmd::Show => {
            let cfg: Config = ctx.store.load()?;
            let mut v = serde_json::to_value(&cfg).unwrap_or_default();
            if ctx.json() {
                v["schema"] = "config/v1".into();
                output::json(&v);
            } else if v.as_object().is_some_and(|o| o.is_empty()) {
                ctx.note(&format!("no settings (`{BIN} profiles add <NAME>` adds a login)"));
            } else {
                output::render(&v);
            }
            Ok(())
        }
    }
}

// ------------------------------------------------------------ the site

/// A member-site command, run as the binary: its exit code is the
/// process's. The arguments are checked before the profile, the vault or
/// the site.
fn site(ctx: &Ctx) -> Result<(), CliError> {
    crate::site_cmd::check_args(ctx.cli, &pk_cli_core::dates::fmt_iso(pk_cli_core::dates::today_local()))?;
    let profile = ctx.profile()?;
    let env = crate::site_cmd::Env::for_binary()?;
    let stdout = std::io::stdout();
    let code = crate::site_cmd::run(ctx.cli, &env, &profile, &mut stdout.lock())?;
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}
