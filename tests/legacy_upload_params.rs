use actix_web::web;
use base64::{engine::general_purpose::STANDARD, Engine};
use mysub::api::sub::{sub_process, SubconverterQuery};
use mysub::parser::subparser::{FetchedSubscription, ManagedSource, SourceKind};
use mysub::Settings;

#[actix_web::test]
async fn legacy_upload_parameters_do_not_change_conversion_response() {
    mysub::update_settings_from_content(
        "[common]\nreload_conf_on_request=false\n[node_pref]\nappend_sub_userinfo=true\n",
    )
    .await
    .unwrap();
    {
        let mut global = Settings::current_mut();
        std::sync::Arc::make_mut(&mut *global).pref_path = "test-in-memory".into();
    }
    let usage = "upload=11; download=22; total=33; expire=1800000000";
    let credentials = STANDARD.encode("aes-128-gcm:fixture");
    let request = |extra: &str| {
        let params = format!("target=clash&list=true&filename=fixture.yaml{extra}");
        let mut query = web::Query::<SubconverterQuery>::from_query(&params)
            .unwrap()
            .into_inner();
        query.managed_sources.push(ManagedSource {
            id: "fixture".into(),
            kind: SourceKind::Subscription,
            tags: Vec::new(),
            input: String::new(),
            subscription: Some(FetchedSubscription {
                body: format!("ss://{credentials}@node.example:443#synthetic-node"),
                user_info: Some(usage.into()),
            }),
        });
        query
    };
    let without_upload = request("");
    let with_upload = request("&upload=true&upload_path=old.txt");
    assert_eq!(
        serde_json::to_value(&without_upload).unwrap(),
        serde_json::to_value(&with_upload).unwrap()
    );

    let without_upload = sub_process(None, without_upload).await.unwrap();
    let with_upload = sub_process(None, with_upload).await.unwrap();

    assert_eq!(without_upload.status_code, 200);
    assert_eq!(with_upload.status_code, 200, "{}", with_upload.content);
    assert_eq!(
        without_upload.headers["Content-Disposition"],
        "attachment; filename=\"fixture.yaml\"; filename*=utf-8''"
    );
    assert_eq!(without_upload.headers["Subscription-UserInfo"], usage);
    let without_upload = serde_json::to_value(without_upload).unwrap();
    let with_upload = serde_json::to_value(with_upload).unwrap();
    assert_eq!(without_upload, with_upload);
    assert!(with_upload.get("upload_status").is_none());
}
