mod app;
mod astro;
mod bridge;
mod data;
mod i18n;
mod schedule;
mod state;
mod views;
mod views2;

fn main() {
    console_error_panic_hook::set_once();
    // Remove the static boot screen before Leptos appends the live app to <body>.
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector("#app").ok().flatten())
    {
        root.set_inner_html("");
    }
    leptos::mount::mount_to_body(app::App);
}
