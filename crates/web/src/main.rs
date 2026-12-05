mod app;
mod camera;
mod components;
mod db;
mod ocr;
mod play;
mod pages;
mod prefs;
mod splash;
mod state;
mod sync;
mod time;
mod vault;

fn main() {
    // Chốt chặn: IndexedDB trên iOS đôi khi treo khi mở → không để splash đứng mãi.
    leptos::prelude::set_timeout(splash::hide, std::time::Duration::from_secs(4));
    leptos::mount::mount_to_body(app::App);
}
