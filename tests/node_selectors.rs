use actix_web::{rt, web, App, HttpResponse, HttpServer};
use base64::{engine::general_purpose::STANDARD, Engine};
use mysub::api::sub::{sub_process, SubconverterQuery};
use mysub::Settings;
use std::net::TcpListener;

#[actix_web::test]
async fn conversion_applies_selectors_and_preserves_emoji_only_names() {
    mysub::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    {
        let mut global = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *global);
        settings.pref_path = "test-in-memory".into();
        settings.base_path = directory.path().to_str().unwrap().into();
        settings.clash_base = "embedded://base/base/shadowrocket.yaml".into();
    }
    let config = directory.path().join("selectors.ini");
    std::fs::write(
        &config,
        "[custom]\nenable_rule_generator=false\n\
         custom_proxy_group=Secure`select`!!SECURITY=^TLS$!!^Primary$\n",
    )
    .unwrap();
    let nodes = [
        ("😀Primary", 443, "tls"),
        ("😀Backup", 443, ""),
        ("😀 😁", 443, "tls"),
        ("😀Primary", 80, "tls"),
    ]
    .into_iter()
    .map(|(name, port, tls)| {
        let node = serde_json::json!({
            "v": 2, "ps": name, "add": "node.example", "port": port,
            "id": "11111111-1111-1111-1111-111111111111", "aid": 0,
            "net": "ws", "path": "/", "tls": tls,
        });
        format!("vmess://{}", STANDARD.encode(node.to_string()))
    })
    .collect::<Vec<_>>()
    .join("\n");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let source = format!("http://{}/nodes", listener.local_addr().unwrap());
    let server = HttpServer::new(move || {
        let nodes = nodes.clone();
        App::new().route(
            "/nodes",
            web::get().to(move || {
                let nodes = nodes.clone();
                async { HttpResponse::Ok().body(nodes) }
            }),
        )
    })
    .workers(1)
    .listen(listener)
    .unwrap()
    .run();
    let handle = server.handle();
    rt::spawn(server);
    let response = sub_process(
        None,
        SubconverterQuery {
            target: Some("clash".into()),
            new_name: Some(true),
            url: Some(source),
            config: Some(config.to_str().unwrap().into()),
            exclude: Some("!!PORT=80!!Primary$".into()),
            remove_emoji: Some(true),
            add_emoji: Some(false),
            ..Default::default()
        },
    )
    .await;
    handle.stop(true).await;
    let response = response.unwrap();
    assert_eq!(response.status_code, 200, "{}", response.content);
    let output: serde_yaml::Value = serde_yaml::from_str(&response.content).unwrap();
    let names = output["proxies"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|node| node["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(names, ["Primary", "Backup", "😀 😁"]);
    let secure = &output["proxy-groups"][0];
    assert_eq!(secure["name"], "Secure");
    assert_eq!(
        serde_yaml::from_value::<Vec<String>>(secure["proxies"].clone()).unwrap(),
        ["Primary"]
    );
}
