// Pages Function: chuyển mọi /api/* sang Worker Rust (crates/api) qua service binding.
// Worker không có URL công khai (workers_dev = false); chỉ đi được qua đây.
export const onRequest = ({ request, env }) => env.API.fetch(request);
