fn main() {
    std::process::exit(umber::cli::run(std::env::args().skip(1).collect()));
}
