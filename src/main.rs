use clap::Parser;
use ibis::{Cli, ibis};

fn main() {
    ibis(Cli::parse());
}
