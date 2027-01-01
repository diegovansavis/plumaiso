mod core;
#[cfg(windows)]
mod gui;

fn main() {
    #[cfg(windows)]
    gui::run();
    #[cfg(not(windows))]
    println!("PlumaISO é um programa Windows. Núcleo compilado para teste.");
}
