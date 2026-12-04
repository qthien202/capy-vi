//! Worker chỉ nhận `/api/*` (xem `run_worker_first` trong wrangler.toml);
//! mọi đường dẫn khác do Cloudflare phục vụ thẳng từ thư mục build của app.

mod auth;
mod photos;
mod sync;

use worker::*;

#[event(fetch, respond_with_errors)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    Router::new()
        .post_async("/api/sync", sync::handle)
        .put_async("/api/photos/:id", photos::put)
        .get_async("/api/photos/:id", photos::get)
        .run(req, env)
        .await
}
