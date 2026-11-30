//! Prints the coding CLIs Sokki finds and whether each is signed in, the
//! way the app sees them. To check detection as an app started from
//! Finder: `env -i HOME=$HOME SHELL=$SHELL PATH=/usr/bin:/bin
//! target/release/examples/find_clis`.

fn main() {
    let t0 = std::time::Instant::now();
    for c in sokki_engine::llm::found_clis() {
        println!("{} {} logged_in={:?}", c.provider, c.path, c.logged_in);
    }
    println!("took {:.2} s", t0.elapsed().as_secs_f64());
}
