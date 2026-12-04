use worker::{Request, Response, Result, RouteContext};

/// Header Cloudflare Access gắn vào mọi request đã đăng nhập.
const ACCESS_EMAIL: &str = "Cf-Access-Authenticated-User-Email";

/// Email người dùng, hoặc response 401 nếu chưa đăng nhập.
///
/// Production: Cloudflare Access đứng trước Worker nên request chưa đăng nhập không tới được đây,
/// và Access ghi đè header này. Local (`wrangler dev`): lấy `DEV_USER` trong `.dev.vars`.
// ponytail: tin header của Access; nếu mở Worker ra ngoài Access (route khác) thì phải
// xác thực JWT `Cf-Access-Jwt-Assertion` bằng khóa công khai của team.
pub fn user(req: &Request, ctx: &RouteContext<()>) -> std::result::Result<String, Result<Response>> {
    if let Ok(Some(email)) = req.headers().get(ACCESS_EMAIL) {
        return Ok(email.to_lowercase());
    }
    if let Ok(dev) = ctx.var("DEV_USER") {
        return Ok(dev.to_string());
    }
    Err(Response::error("Chưa đăng nhập", 401))
}
