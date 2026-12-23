use actix_web::{rt, web, App, HttpRequest, HttpResponse, HttpServer};
use mysub::api::sub::{sub_process, sub_process_with_quanx_mitm, QuanxMitm, SubconverterQuery};
use mysub::models::ProxyGroupConfig;
use mysub::Settings;
use std::net::TcpListener;

const NODE: &str = "shadowsocks = inline.example:443, method=aes-128-gcm, password=fixture, fast-open=true, tag=Inline";
const OTHER_TARGET_NODE: &str =
    "ss://YWVzLTEyOC1nY206Zml4dHVyZQ@other-target.example:443#OtherTarget";
const TLS_NODES: &str = concat!(
    "http = http.example:443, over-tls=true, tls-host=web.example, tag=HTTPS\n",
    "socks5 = socks.example:443, over-tls=true, tls-host=tls.example, tls-verification=true, tag=SOCKS",
);
const EMPTY_PROFILE: &str = r#"[general]
dns_exclusion_list = *.cmpassport.com, *.jegotrip.com.cn, *.icitymobile.mobi, id6.me

[dns]
no-ipv6
server = 223.5.5.5
server = 114.114.114.114
server = 119.29.29.29
server = 8.8.8.8

[policy]

[filter_local]
final, proxy

[server_remote]
;https://raw.githubusercontent.com/crossutility/Quantumult-X/master/server.snippet, tag=Sample-01

[filter_remote]
FILTER_REGION, tag=CN, force-policy=direct, inserted-resource=true, enabled=true
FILTER_LAN, tag=LAN, force-policy=direct, inserted-resource=true, enabled=true

[rewrite_remote]
;https://raw.githubusercontent.com/crossutility/Quantumult-X/master/sample-import-rewrite.snippet, tag=Sample, enabled=true

[rewrite_local]
;^http://example\.com/resource1/1/ url reject

[mitm]
;hostname = *.example.com

[server_local]"#;
const QUANX_UA: &str = "Quantumult X";

async fn variant(request: HttpRequest) -> HttpResponse {
    if request
        .headers()
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        == Some(QUANX_UA)
    {
        HttpResponse::NoContent().finish()
    } else {
        HttpResponse::Ok().body(OTHER_TARGET_NODE)
    }
}

#[actix_web::test]
async fn quanx_skips_empty_sources_and_converts_native_profiles() {
    mysub::update_settings_from_content(include_str!("../base/config/my-sub-pref.ini"))
        .await
        .unwrap();
    {
        let mut current = Settings::current_mut();
        let settings = std::sync::Arc::make_mut(&mut *current);
        settings.pref_path = "test-in-memory".into();
        settings.reload_conf_on_request = false;
        settings.skip_failed_links = false;
        settings.custom_proxy_groups = vec![ProxyGroupConfig {
            name: "Inherited".into(),
            proxies: vec![".*".into()],
            ..Default::default()
        }];
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = HttpServer::new(|| {
        App::new()
            .route("/variant", web::get().to(variant))
            .route(
                "/empty-profile",
                web::get().to(|| async { HttpResponse::Ok().body(EMPTY_PROFILE) }),
            )
            .route(
                "/empty-yaml",
                web::get().to(|| async { HttpResponse::Ok().body("proxies: []\n") }),
            )
            .route(
                "/full-profile",
                web::get().to(|| async {
                    HttpResponse::Ok().body(format!(
                        "[general]\n[server_local]\n{NODE}\n{TLS_NODES}\n[server_remote]\nhttps://remote.example/nodes, tag=Remote\n[mitm]\npassphrase=SOURCE_ONLY\n"
                    ))
                }),
            )
            .route(
                "/snippet",
                web::get().to(|| async { HttpResponse::Ok().body(format!("{NODE}\n{TLS_NODES}")) }),
            )
            .route(
                "/invalid",
                web::get().to(|| async { HttpResponse::Ok().body("<html>Unavailable</html>") }),
            )
            .route(
                "/failed",
                web::get()
                    .to(|| async { HttpResponse::ServiceUnavailable().body(EMPTY_PROFILE) }),
            )
    })
    .workers(1)
    .listen(listener)
    .unwrap()
    .run();
    let handle = server.handle();
    rt::spawn(server);

    let query = SubconverterQuery {
        target: Some("quanx".into()),
        url: Some(format!(
            "{origin}/variant|{origin}/empty-profile|{origin}/empty-yaml|{origin}/full-profile"
        )),
        config: Some("embedded://base/config/main.ini".into()),
        list: Some(false),
        ..Default::default()
    };
    let mitm = QuanxMitm {
        passphrase: "alias-ca".into(),
        p12: "fixture".into(),
    };
    for profile in ["main", "universal", "apple-tv"] {
        let full = sub_process_with_quanx_mitm(
            Some("https://sub.example/phone".into()),
            SubconverterQuery {
                config: Some(format!("embedded://base/config/{profile}.ini")),
                ..query.clone()
            },
            Some(&mitm),
        )
        .await
        .unwrap();
        assert_eq!(full.status_code, 200, "{profile}: {}", full.content);
        assert!(full
            .content
            .contains("https://sub.example/phone?target=quanx&list=true, tag=Nodes,"));
        assert!(full.content.contains("passphrase=alias-ca"));
        assert!(!full.content.contains("SOURCE_ONLY"));
        assert!(!full.content.contains("remote.example"));
        assert!(!full.content.contains("tag=Sample-01"));
        let main_fallback = if profile == "universal" {
            "available=主要轮换,"
        } else {
            "available=Main Fallback,"
        };
        assert!(full.content.contains(main_fallback), "{profile}");
        assert!(!full.content.contains("Inherited"));
        if profile == "apple-tv" {
            assert!(full.content.contains("available=69yun Emby,"));
            assert!(!full.content.contains("static=Restricted Sites,"));
            assert!(!full.content.contains("url-latency-benchmark="));
        }
    }

    let list = sub_process(
        None,
        SubconverterQuery {
            list: Some(true),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(list.status_code, 200, "{}", list.content);
    assert!(list.content.contains("inline.example:443"));
    assert!(list.content.contains("fast-open=true"));
    assert!(list.content.contains("tag=Inline"));
    assert!(list.content.contains("over-tls=true, tls-host=web.example"));
    assert!(list.content.contains(
        "socks5 = socks.example:443, over-tls=true, tls-host=tls.example, tls-verification=true"
    ));
    assert!(!list.content.contains("[server_local]"));
    assert!(!list.content.contains("remote.example"));
    assert!(!list.content.contains("other-target.example"));

    let snippet = sub_process(
        None,
        SubconverterQuery {
            url: Some(format!("{origin}/snippet")),
            list: Some(true),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(snippet.status_code, 200, "{}", snippet.content);
    assert_eq!(snippet.content, list.content);

    let clash = sub_process(
        None,
        SubconverterQuery {
            target: Some("clash".into()),
            url: Some(format!("{origin}/variant|{origin}/full-profile")),
            list: Some(true),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(clash.status_code, 200, "{}", clash.content);
    assert!(clash.content.contains("other-target.example"));
    assert!(clash.content.contains("inline.example"));

    let clash_with_empty_source = sub_process(
        None,
        SubconverterQuery {
            target: Some("clash".into()),
            url: Some(format!("{origin}/empty-profile|{origin}/variant")),
            list: Some(true),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(clash_with_empty_source.status_code, 422);
    assert_eq!(clash_with_empty_source.content, "Conversion failed");
    assert_eq!(
        clash_with_empty_source.headers["x-sub-error-code"],
        "SOURCE_CONTENT_INVALID"
    );

    let failing = sub_process(
        None,
        SubconverterQuery {
            url: Some(format!("{origin}/failed|{origin}/full-profile")),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(failing.status_code, 502);
    assert_eq!(failing.content, "Conversion failed");
    assert_eq!(failing.headers["x-sub-error-code"], "SOURCE_HTTP_ERROR");
    assert_eq!(failing.headers["x-sub-error-upstream-status"], "503");

    let invalid = sub_process(
        None,
        SubconverterQuery {
            url: Some(format!("{origin}/invalid|{origin}/full-profile")),
            ..query.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(invalid.status_code, 422);
    assert_eq!(invalid.content, "Conversion failed");
    assert_eq!(
        invalid.headers["x-sub-error-code"],
        "SOURCE_CONTENT_INVALID"
    );

    let all_empty = sub_process_with_quanx_mitm(
        Some("https://sub.example/phone".into()),
        SubconverterQuery {
            url: Some(format!("{origin}/empty-profile")),
            ..query
        },
        Some(&mitm),
    )
    .await
    .unwrap();
    assert_eq!(all_empty.status_code, 422);
    assert_eq!(all_empty.content, "Conversion failed");
    assert_eq!(all_empty.headers["x-sub-error-code"], "NO_NODES");

    handle.stop(true).await;
}
