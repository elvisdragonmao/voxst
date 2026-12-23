use clap::Parser;

#[derive(Parser)]
struct Args {
    #[arg(long, hide = true, requires = "listen")]
    server_mode: bool,

    #[arg(long, default_value = "127.0.0.1")]
    server: String,

    #[arg(long, default_value_t = 46000)]
    port: u16,

    #[arg(long, default_value = "Player")]
    name: String,

    #[arg(long)]
    listen: Option<String>,

    #[arg(long, default_value = voxst::world::HOME)]
    world: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{self, IsTerminal};
    let args = Args::parse();
    if args.server_mode {
        return voxst::server::run(
            args.listen.as_deref().unwrap(),
            args.port,
            args.world.as_ref(),
            true,
        );
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(
            "Voxst requires an interactive terminal. Run cargo run --release in Terminal.".into(),
        );
    }
    let (width, height) = crossterm::terminal::size()?;

    voxst::run(
        width as usize,
        height as usize,
        &args.server,
        args.port,
        &args.name,
        args.listen.as_deref(),
        &args.world,
    )
}
