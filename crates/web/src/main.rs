mod app;
mod camera;
mod components;
mod db;
mod pages;
mod prefs;
mod splash;
mod state;
mod sync;
mod time;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
