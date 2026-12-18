//! Integration tests: the real HTTP client against a wiremock server speaking
//! the Gemini Interactions API.

use std::io::Cursor;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use image::{ImageBuffer, ImageFormat, Rgb};
use nano4k_lib::gemini::{ClientConfig, GeminiClient, GenerateParams, InputImage, RetryPolicy};
use nano4k_lib::history::HistoryRepo;
use nano4k_lib::service::{generate_and_store, GenerateRequest};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const KEY: &str = "test-key-1234567890";
const CREATE: &str = "/v1beta/interactions";

fn png(w: u32, h: u32) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, _> =
        ImageBuffer::from_fn(w, h, |x, y| Rgb([x as u8, y as u8, 200]));
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).unwrap();
    buf.into_inner()
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn fixture(name: &str) -> Value {
    let p = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// The success fixture with a real PNG swapped in for the placeholder data.
fn success_body(image: &[u8]) -> Value {
    let mut v = fixture("interaction_success.json");
    v["steps"][1]["content"][1]["data"] = json!(b64(image));
    v
}

fn config(server: &MockServer) -> ClientConfig {
    ClientConfig {
        base_url: server.uri(),
        timeout: Duration::from_secs(5),
        retry: RetryPolicy {
            max_attempts: 3,
            base_delay: Duration::from_millis(5),
            max_delay: Duration::from_millis(20),
        },
        poll_interval: Duration::from_millis(10),
    }
}

fn client(server: &MockServer) -> GeminiClient {
    GeminiClient::new(KEY, config(server)).unwrap()
}

fn params() -> GenerateParams {
    GenerateParams {
        model: "gemini-3-pro-image".into(),
        prompt: "a red fox in snow".into(),
        aspect_ratio: Some("16:9".into()),
        image_size: Some("4K".into()),
        output_mime: Some("image/png".into()),
        references: vec![],
    }
}

#[tokio::test]
async fn generate_sends_correct_request_and_decodes_image() {
    let server = MockServer::start().await;
    let image = png(32, 18);
    Mock::given(method("POST"))
        .and(path(CREATE))
        .and(header("x-goog-api-key", KEY))
        .and(header("Api-Revision", "2026-05-20"))
        .and(body_partial_json(json!({
            "model": "gemini-3-pro-image",
            "input": [{"type": "text", "text": "a red fox in snow"}],
            "response_format": {
                "type": "image",
                "mime_type": "image/png",
                "aspect_ratio": "16:9",
                "image_size": "4K"
            },
            "store": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(success_body(&image)))
        .expect(1)
        .mount(&server)
        .await;

    let out = client(&server).generate(&params()).await.unwrap();
    assert_eq!(out.bytes, image);
    assert_eq!(out.mime_type, "image/png");
    assert_eq!(out.text.as_deref(), Some("Here is your fox."));
    assert_eq!(out.usage.unwrap().total_output_tokens, Some(2000));
}

#[tokio::test]
async fn eight_k_request_for_nano_banana_3() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(CREATE))
        .and(body_partial_json(json!({
            "model": "gemini-nano-banana-3",
            "response_format": {"image_size": "8K", "aspect_ratio": "21:9"}
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(success_body(&png(4, 2))))
        .expect(1)
        .mount(&server)
        .await;
    let mut p = params();
    p.model = "gemini-nano-banana-3".into();
    p.image_size = Some("8K".into());
    p.aspect_ratio = Some("21:9".into());
    client(&server).generate(&p).await.unwrap();
}

#[tokio::test]
async fn reference_images_are_sent_as_input_items() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(CREATE))
        .and(body_partial_json(json!({
            "input": [
                {"type": "text", "text": "a red fox in snow"},
                {"type": "image", "mime_type": "image/jpeg", "data": "AQID"}
            ]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(success_body(&png(2, 2))))
        .expect(1)
        .mount(&server)
        .await;

    let mut p = params();
    p.references = vec![InputImage {
        mime_type: "image/jpeg".into(),
        bytes: vec![1, 2, 3],
    }];
    client(&server).generate(&p).await.unwrap();
}

#[tokio::test]
async fn in_progress_interaction_is_polled_until_completed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(CREATE))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id": "int-42", "status": "in_progress", "steps": []})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1beta/interactions/int-42"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id": "int-42", "status": "in_progress"})),
        )
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1beta/interactions/int-42"))
        .and(header("x-goog-api-key", KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(success_body(&png(3, 3))))
        .expect(1)
        .mount(&server)
        .await;
    let out = client(&server).generate(&params()).await.unwrap();
    assert_eq!(image::load_from_memory(&out.bytes).unwrap().width(), 3);
}

#[tokio::test]
async fn polling_gives_up_at_the_deadline() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id": "slow", "status": "in_progress"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id": "slow", "status": "in_progress"})),
        )
        .mount(&server)
        .await;
    let mut cfg = config(&server);
    cfg.timeout = Duration::from_millis(200);
    cfg.poll_interval = Duration::from_millis(20);
    let e = GeminiClient::new(KEY, cfg)
        .unwrap()
        .generate(&params())
        .await
        .unwrap_err();
    assert_eq!(e.kind(), "timeout");
}

#[tokio::test]
async fn bad_key_maps_to_auth_without_retry() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(CREATE))
        .respond_with(ResponseTemplate::new(400).set_body_json(fixture("error_bad_key.json")))
        .expect(1)
        .mount(&server)
        .await;
    let e = client(&server).generate(&params()).await.unwrap_err();
    assert_eq!(e.kind(), "auth");
    assert!(e.to_string().contains("API key not valid"));
}

#[tokio::test]
async fn forbidden_maps_to_auth() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "error": {"code": 403, "message": "Permission denied", "status": "PERMISSION_DENIED"}
        })))
        .mount(&server)
        .await;
    assert_eq!(
        client(&server)
            .generate(&params())
            .await
            .unwrap_err()
            .kind(),
        "auth"
    );
}

#[tokio::test]
async fn retries_429_then_succeeds() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(CREATE))
        .respond_with(ResponseTemplate::new(429).set_body_json(json!({
            "error": {"code": 429, "message": "Resource exhausted", "status": "RESOURCE_EXHAUSTED"}
        })))
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(CREATE))
        .respond_with(ResponseTemplate::new(200).set_body_json(success_body(&png(4, 4))))
        .expect(1)
        .mount(&server)
        .await;
    client(&server).generate(&params()).await.unwrap();
}

#[tokio::test]
async fn persistent_503_gives_server_error_after_max_attempts() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503).set_body_string("upstream overloaded"))
        .expect(3)
        .mount(&server)
        .await;
    let e = client(&server).generate(&params()).await.unwrap_err();
    assert_eq!(e.kind(), "server");
    assert!(e.to_string().contains("upstream overloaded"));
}

#[tokio::test]
async fn persistent_429_gives_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429))
        .expect(3)
        .mount(&server)
        .await;
    assert_eq!(
        client(&server)
            .generate(&params())
            .await
            .unwrap_err()
            .kind(),
        "rate_limited"
    );
}

#[tokio::test]
async fn invalid_argument_is_not_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": {"code": 400, "message": "Unsupported image size", "status": "INVALID_ARGUMENT"}
        })))
        .expect(1)
        .mount(&server)
        .await;
    let e = client(&server).generate(&params()).await.unwrap_err();
    assert_eq!(e.kind(), "invalid_request");
}

#[tokio::test]
async fn failed_safety_and_text_only_interactions() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(fixture("interaction_failed_safety.json")),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(fixture("interaction_text_only.json")),
        )
        .mount(&server)
        .await;
    let c = client(&server);
    let e = c.generate(&params()).await.unwrap_err();
    assert_eq!(e.kind(), "blocked");
    assert!(e.to_string().contains("safety filters"));
    let e = c.generate(&params()).await.unwrap_err();
    assert_eq!(e.kind(), "no_image");
    assert!(e.to_string().contains("more detail"));
}

#[tokio::test]
async fn malformed_body_is_bad_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>proxy error</html>"))
        .mount(&server)
        .await;
    assert_eq!(
        client(&server)
            .generate(&params())
            .await
            .unwrap_err()
            .kind(),
        "bad_response"
    );
}

#[tokio::test]
async fn slow_server_times_out() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(success_body(&png(2, 2)))
                .set_delay(Duration::from_millis(1500)),
        )
        .mount(&server)
        .await;
    let mut cfg = config(&server);
    cfg.timeout = Duration::from_millis(300);
    let c = GeminiClient::new(KEY, cfg).unwrap();
    assert_eq!(c.generate(&params()).await.unwrap_err().kind(), "timeout");
}

#[tokio::test]
async fn large_4k_sized_payload_roundtrips() {
    // ~4K-ish noisy PNG, so the body is multi-megabyte like a real response.
    let server = MockServer::start().await;
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_fn(4096, 2304, |x, y| {
        let h = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)) as u8;
        Rgb([h, h.wrapping_mul(3), h.wrapping_add(x as u8)])
    });
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).unwrap();
    let bytes = buf.into_inner();
    assert!(
        bytes.len() > 5_000_000,
        "fixture should be large, was {}",
        bytes.len()
    );
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(success_body(&bytes)))
        .mount(&server)
        .await;
    let out = client(&server).generate(&params()).await.unwrap();
    assert_eq!(out.bytes.len(), bytes.len());
}

#[tokio::test]
async fn list_models_follows_pagination_and_sends_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .and(header("x-goog-api-key", KEY))
        .and(query_param("pageToken", "p2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models": [{"name": "models/gemini-3.1-flash-image", "supportedGenerationMethods": ["generateContent"]}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("models_page1.json")))
        .mount(&server)
        .await;

    let raw = client(&server).list_models().await.unwrap();
    assert_eq!(raw.len(), 4);
    let models = nano4k_lib::gemini::catalog::models_from_api(&raw);
    let live: Vec<_> = models
        .iter()
        .filter(|m| m.live)
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(live, ["gemini-3-pro-image", "gemini-3.1-flash-image"]);
}

fn gen_request(refs: Vec<String>) -> GenerateRequest {
    GenerateRequest {
        model: "gemini-3-pro-image".into(),
        prompt: "fox".into(),
        aspect_ratio: Some("16:9".into()),
        image_size: Some("4K".into()),
        reference_paths: refs,
        output_format: Some("png".into()),
    }
}

#[tokio::test]
async fn end_to_end_generate_saves_file_and_history() {
    let server = MockServer::start().await;
    let image = png(64, 36);
    Mock::given(method("POST"))
        .and(path(CREATE))
        .respond_with(move |req: &Request| {
            // two reference images arrive after the prompt
            let v: Value = serde_json::from_slice(&req.body).unwrap();
            assert_eq!(v["input"].as_array().unwrap().len(), 3);
            assert_eq!(v["response_format"]["mime_type"], "image/png");
            ResponseTemplate::new(200).set_body_json(success_body(&image))
        })
        .expect(1)
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let refs: Vec<String> = (0..2)
        .map(|i| {
            let p = dir.path().join(format!("ref{i}.png"));
            std::fs::write(&p, png(16, 16)).unwrap();
            p.to_string_lossy().into_owned()
        })
        .collect();

    let repo = Mutex::new(HistoryRepo::in_memory().unwrap());
    let out_dir = dir.path().join("out");
    let thumb_dir = dir.path().join("cache/thumbs");
    let item = generate_and_store(
        &client(&server),
        &repo,
        &out_dir,
        &thumb_dir,
        gen_request(refs.clone()),
    )
    .await
    .unwrap();

    assert_eq!((item.width, item.height), (64, 36));
    assert_eq!(item.cost_usd, Some(0.24));
    assert_eq!(item.reference_paths, refs);
    assert!(std::path::Path::new(&item.file_path).starts_with(&out_dir));
    let thumb = std::path::Path::new(item.thumb_path.as_ref().unwrap());
    assert!(thumb.starts_with(&thumb_dir) && thumb.exists());
    // nothing hidden left in the user's folder
    assert_eq!(std::fs::read_dir(&out_dir).unwrap().count(), 1);
    let saved = std::fs::read(&item.file_path).unwrap();
    assert!(String::from_utf8_lossy(&saved).contains("\"prompt\":\"fox\""));
    let listed = repo.lock().unwrap().list(10, 0, None).unwrap();
    assert_eq!(listed, vec![item]);
}

#[tokio::test]
async fn end_to_end_failure_writes_nothing() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(fixture("interaction_failed_safety.json")),
        )
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let repo = Mutex::new(HistoryRepo::in_memory().unwrap());
    let out_dir = dir.path().join("out");
    let r = generate_and_store(
        &client(&server),
        &repo,
        &out_dir,
        &out_dir,
        gen_request(vec![]),
    )
    .await;
    assert!(r.is_err());
    assert!(!out_dir.exists());
    assert!(repo.lock().unwrap().list(10, 0, None).unwrap().is_empty());
}

/// Real API call. Costs money: `GEMINI_API_KEY=... cargo test -- --ignored live_`
#[tokio::test]
#[ignore]
async fn live_smoke_test_1k() {
    let key = std::env::var("GEMINI_API_KEY").expect("GEMINI_API_KEY");
    let c = GeminiClient::new(key, ClientConfig::default()).unwrap();
    let models = c.list_models().await.unwrap();
    assert!(!nano4k_lib::gemini::catalog::models_from_api(&models).is_empty());
    let mut p = params();
    p.image_size = Some("1K".into());
    p.prompt = "a tiny watercolor banana on white paper".into();
    let img = c.generate(&p).await.unwrap();
    assert!(image::load_from_memory(&img.bytes).is_ok());
}
