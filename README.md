![Laravel Rust Zapier](banners/laravel-rust-zapier.png)

# Laravel Rust Zapier

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-zapier?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-zapier/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-zapier/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-zapier/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-zapier?style=flat-square)](LICENSE.md)

[Zapier](https://zapier.com/) client for [Laravel for Rust](https://laravel.com/rust): send data to named Catch Hooks, and manage zaps, tasks and the profile through the API.

Rust port of [jeffersongoncalves/laravel-zapier](https://github.com/jeffersongoncalves/laravel-zapier). Named hooks come from env (`ZAPIER_HOOKS`) instead of `config/zapier.php`; failures are `Err` with the HTTP status and body.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-zapier = { git = "https://github.com/jeffersongoncalves/laravel-rust-zapier" }
```

```rust
providers.add(laravel_rust_zapier::ZapierServiceProvider);
```

| Env | Default | |
|---|---|---|
| `ZAPIER_HOOKS` | empty | `new-lead=https://hooks.zapier.com/...;order-paid=https://...` |
| `ZAPIER_HOOK_NEW_LEAD` | unset | Shortcut for the `new-lead` hook |
| `ZAPIER_API_KEY` | empty | `X-API-Key`, only for the API calls |
| `ZAPIER_BASE_URL` | `https://api.zapier.com/v1` | |
| `ZAPIER_TIMEOUT` | `10` | Seconds |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_zapier::Zapier;
use serde_json::json;

async fn lead(zapier: Inject<Zapier>) -> laravel::Result<()> {
    // a named hook, or a full Catch Hook URL
    zapier.send("new-lead", &json!({ "name": "Ann", "email": "ann@example.com" })).await?;

    let zaps = zapier.zaps().await?;
    zapier.disable_zap("123456").await?;
    Ok(())
}
```

| Call | |
|---|---|
| `send(hook, &data)`, `hook_url(hook)` | Catch Hooks, no API key needed |
| `zaps()`, `zap(id)`, `enable_zap(id)`, `disable_zap(id)`, `tasks(zap)`, `profile()` | API, needs `ZAPIER_API_KEY` |

## Errors

`Result<Value, ZapierError>`: `Missing` (no API key or unknown hook; nothing was sent), `Api { status, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
