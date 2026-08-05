const HELP: &str = "\
cargo xtask

USAGE:
  cargo xtask [OPTIONS] [TASK]

FLAGS:
  -h, --help      Prints help information

TASKS:
  ci                  Runs all checks required on CI
  check [all]         Runs all checks
  check install       Installs every dependency that is needed to perform checks
  check fmt           Checks formatting
  check typos         Checks for typos in the codebase
  check tests         Runs tests
  check lints         Checks lints
  check wasm          Ensures wasm module is compatible for the web
  check locks         Checks for lock files that needs to be updated
  web install         Install dependencies required to build Web Client
  web build [--dev] [--features <comma-separated>]
                      Build WASM target and Web Client
  fuzz install        Installs required dependencies for fuzzing
  fuzz run            Fuzz all targets for a few seconds
  fuzz corpus-min [--target <NAME>]
                      Minify fuzzing corpus for a specific target (or all if unspecified)
  fuzz corpus-push    Push fuzzing corpus to Azure storage
  fuzz corpus-fetch   Fetch fuzzing corpus from Azure storage
  duvet install       Install appropriate duvet binary in ./.cargo/local_root folder
  duvet report        Generates specification compliance report
  deploy gh-pages     Deploys GitHub pages
  cov install         Install cargo-llvm-cov in ./.cargo/local_root folder
  cov update          Updates coverage data in the cov-data branch
  cov report [--html] Generates a coverage report (optionally, a HTML report)
  cov report-gh --repo <REPO_NAME> --pr <PR_ID>
                      Generates a coverage report, posting a comment in GitHub PR
  cov grcov           Generates a nice HTML report using code-coverage data from tests and fuzz targets
  ffi install         Installs the pinned diplomat-tool used to generate the C# bindings
  ffi bindings [--skip-dotnet-build]
                      Regenerates the C# bindings (requires `ffi install` first)
  ffi build [--release]
                      Builds the native FFI dynamic library
  clean               Clean workspace
";

pub fn print_help() {
    println!("{HELP}");
}

pub struct Args {
    pub verbose: bool,
    pub action: Action,
}

pub enum Action {
    ShowHelp,
    CheckAll,
    CheckInstall,
    CheckFmt,
    CheckTypos,
    CheckTests,
    CheckLints,
    CheckWasm,
    CheckLocks,
    FuzzInstall,
    FuzzRun {
        duration: Option<u32>,
        target: Option<String>,
    },
    FuzzCorpusMin {
        target: Option<String>,
    },
    FuzzCorpusFetch,
    FuzzCorpusPush,
    DuvetInstall,
    DuvetReport,
    DeployGitHubPages,
    CovInstall,
    CovUpdate,
    CovReport {
        html_report: bool,
    },
    CovReportGitHub {
        repo: String,
        pr: u32,
    },
    CovGrcov,
    Clean,
    FfiInstall,
    FfiBuildDll {
        release: bool,
    },
    FfiBuildBindings {
        skip_dotnet_build: bool,
    },
    WebInstall,
    WebBuild {
        dev: bool,
        features: Option<String>,
    },
}

pub fn parse_args() -> anyhow::Result<Args> {
    let mut args = pico_args::Arguments::from_env();

    let action = if args.contains(["-h", "--help"]) {
        Action::ShowHelp
    } else {
        match args.subcommand()?.as_deref() {
            Some("ci") => Action::CheckAll,
            Some("check") => match args.subcommand()?.as_deref() {
                Some("fmt") => Action::CheckFmt,
                Some("typos") => Action::CheckTypos,
                Some("tests") => Action::CheckTests,
                Some("lints") => Action::CheckLints,
                Some("wasm") => Action::CheckWasm,
                Some("locks") => Action::CheckLocks,
                Some("install") => Action::CheckInstall,
                Some("all") | None => Action::CheckAll,
                Some(_) => anyhow::bail!("Unknown check action"),
            },
            Some("web") => match args.subcommand()?.as_deref() {
                Some("install") | None => Action::WebInstall,
                Some("build") => Action::WebBuild {
                    dev: args.contains("--dev"),
                    features: args.opt_value_from_str("--features")?,
                },
                Some(_) => anyhow::bail!("Unknown web action"),
            },
            Some("fuzz") => match args.subcommand()?.as_deref() {
                Some("install") => Action::FuzzInstall,
                Some("run") | None => Action::FuzzRun {
                    duration: args.opt_value_from_str("--duration")?,
                    target: args.opt_value_from_str("--target")?,
                },
                Some("corpus-min") => Action::FuzzCorpusMin {
                    target: args.opt_value_from_str("--target")?,
                },
                Some("corpus-fetch") => Action::FuzzCorpusFetch,
                Some("corpus-push") => Action::FuzzCorpusPush,
                Some(_) => anyhow::bail!("Unknown fuzz action"),
            },
            Some("duvet") => match args.subcommand()?.as_deref() {
                Some("install") => Action::DuvetInstall,
                Some("report") => Action::DuvetReport,
                None | Some(_) => anyhow::bail!("Unknown duvet action"),
            },
            Some("deploy") => match args.subcommand()?.as_deref() {
                Some("gh-pages") => Action::DeployGitHubPages,
                None | Some(_) => anyhow::bail!("Unknown deploy action"),
            },
            Some("clean") => Action::Clean,
            Some("cov") => match args.subcommand()?.as_deref() {
                Some("install") => Action::CovInstall,
                Some("update") => Action::CovUpdate,
                Some("report") => Action::CovReport {
                    html_report: args.contains("--html"),
                },
                Some("report-gh") => Action::CovReportGitHub {
                    repo: args.value_from_str("--repo")?,
                    pr: args.value_from_str("--pr")?,
                },
                Some("grcov") => Action::CovGrcov,
                None | Some(_) => anyhow::bail!("Unknown cov action"),
            },
            Some("ffi") => match args.subcommand()?.as_deref() {
                Some("install") => Action::FfiInstall,
                Some("bindings") => Action::FfiBuildBindings {
                    skip_dotnet_build: args.contains("--skip-dotnet-build"),
                },
                Some("build") => Action::FfiBuildDll {
                    release: args.contains("--release"),
                },
                None | Some(_) => anyhow::bail!("Unknown ffi action"),
            },
            None | Some(_) => Action::ShowHelp,
        }
    };

    let verbose = args.contains(["-v", "--verbose"]);

    Ok(Args { verbose, action })
}
