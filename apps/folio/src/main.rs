//! Desktop dev host. `cargo run -p folio` opens a phone-sized window;
//! `cargo run -p folio -- --snap home.png --scene dark` renders headless.

fn main() {
    folio::start();
}
