use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_zapier::{Zapier, ZapierConfig, ZapierError, parse_hooks};
use serde_json::{Value, json};

fn zapier(api_key: &str) -> Zapier {
    Zapier::new(ZapierConfig {
        api_key: api_key.into(),
        hooks: parse_hooks("new-lead=https://hooks.zapier.com/hooks/catch/1/abc; broken ;=x"),
        ..ZapierConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[test]
fn parses_hooks() {
    let hooks = parse_hooks("a=https://x; b = https://y ;c=");
    assert_eq!(hooks.len(), 2);
    assert_eq!(hooks["b"], "https://y");
}

#[tokio::test]
async fn sends_to_hooks_and_calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake()
                .with("hooks.zapier.com/*", json!({ "status": "success" }))
                .with("*", json!({ "id": "z1" }));
            let zapier = zapier("key");
            let sent = zapier
                .send("new-lead", &json!({ "email": "ann@acme.com" }))
                .await?;
            assert_eq!(sent["status"], "success");
            zapier
                .send("https://hooks.zapier.com/hooks/catch/9/xyz", &json!({}))
                .await?;
            zapier.enable_zap("z1").await?;

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://hooks.zapier.com/hooks/catch/1/abc");
            assert_eq!(
                sent[0].json::<Value>().unwrap(),
                json!({ "email": "ann@acme.com" })
            );
            assert_eq!(sent[0].header("x-api-key"), None);
            assert_eq!(sent[1].url(), "https://hooks.zapier.com/hooks/catch/9/xyz");
            assert_eq!(sent[2].method(), "POST");
            assert_eq!(sent[2].url(), "https://api.zapier.com/v1/zaps/z1/on");
            assert_eq!(sent[2].header("x-api-key"), Some("key"));
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let http = client::fake().with("*", client::response().status(410).body("gone"));
            assert!(matches!(
                zapier("key").send("unknown", &json!({})).await,
                Err(ZapierError::Missing(_))
            ));
            assert!(matches!(
                zapier("").zaps().await,
                Err(ZapierError::Missing(_))
            ));
            assert_eq!(http.sent().len(), 0);
            match zapier("key").send("new-lead", &json!({})).await {
                Err(ZapierError::Api { status, body }) => {
                    assert_eq!((status, body.as_str()), (410, "gone"))
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
