use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "server")]
struct Args {
    #[arg(long, default_value = "0.0.0.0")]
    listen: String,
    #[arg(long, default_value_t = 46000)]
    port: u16,
    #[arg(long, default_value = voxst::world::HOME)]
    world: PathBuf,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    voxst::server::run(&args.listen, args.port, &args.world, false)
}
