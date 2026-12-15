// Mine: note sheet entry point.

mod addr;
mod app;
mod draw;
mod formula;
mod layout;
mod sheet;

fn main() -> eframe::Result {
    app::run()
}
