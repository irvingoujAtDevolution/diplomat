const HELP: &str = "\
cargo xtask

USAGE:
  cargo xtask [OPTIONS] [TASK]

FLAGS:
  -h, --help      Prints help information

TASKS:
  ci              Runs checks required on CI
  ci formatting   Checks formatting
  ci tests        Runs tests
  ci lints        Checks lints
  ci wasm         Ensures wasm module is compatible for the web
  duvet install   Install appropriate duvet binary in ./target/bin folder
  duvet report    Generate specification compliance report
  deploy gh-pages Deploys GitHub pages
  clean           Clean workspace
";

pub fn print_help() {
    println!("{HELP}");
}

pub enum Action {
    ShowHelp,
    Ci,
    CiFormatting,
    CiTests,
    CiLints,
    CiWasm,
    DuvetInstall,
    DuvetReport,
    DeployGitHubPages,
    Clean,
}

pub fn parse_args() -> anyhow::Result<Action> {
    let mut args = pico_args::Arguments::from_env();

    let action = if args.contains(["-h", "--help"]) {
        Action::ShowHelp
    } else {
        match args.subcommand()?.as_deref() {
            Some("ci") => match args.subcommand()?.as_deref() {
                Some("formatting") => Action::CiFormatting,
                Some("tests") => Action::CiTests,
                Some("lints") => Action::CiLints,
                Some("wasm") => Action::CiWasm,
                None => Action::Ci,
                Some(_) => anyhow::bail!("Unknown CI action"),
            },
            Some("duvet") => match args.subcommand()?.as_deref() {
                Some("install") => Action::DuvetInstall,
                Some("report") => Action::DuvetReport,
                None | Some(_) => anyhow::bail!("Unknown install action"),
            },
            Some("deploy") => match args.subcommand()?.as_deref() {
                Some("gh-pages") => Action::DeployGitHubPages,
                None | Some(_) => anyhow::bail!("Unknown deploy action"),
            },
            Some("clean") => Action::Clean,
            None | Some(_) => Action::ShowHelp,
        }
    };

    Ok(action)
}
