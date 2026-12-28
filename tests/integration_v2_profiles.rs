use actix_web::{rt, web, App, HttpRequest, HttpResponse, HttpServer};
use mysub::interfaces::subconverter::{subconverter, RuleBases, SubconverterConfigBuilder};
use mysub::models::{ProxyGroupConfig, ProxyGroupType};
use mysub::parser::subparser::{ManagedSource, SourceKind};
use mysub::settings::external::external_struct::ExternalSettings;
use mysub::{SubconverterTarget, TemplateArgs};
use serde::Deserialize;
use serde_yaml::Value;
use std::collections::{HashMap, HashSet};
use std::net::TcpListener;

#[derive(Debug, Deserialize)]
struct Fixture {
    sources: Vec<FixtureSource>,
    profiles: HashMap<String, FixtureProfile>,
}

#[derive(Debug, Deserialize)]
struct FixtureSource {
    id: String,
    kind: String,
    tags: Vec<String>,
    nodes: Vec<FixtureNode>,
}

#[derive(Debug, Deserialize)]
struct FixtureNode {
    id: String,
    name: String,
    uri: Option<String>,
    expect: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureProfile {
    source_ids: Vec<String>,
    manual_count: usize,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("fixtures/profiles/v2-nodes.json")).unwrap()
}

fn subscription_body(source: &FixtureSource, allowed_ids: Option<&HashSet<String>>) -> String {
    source
        .nodes
        .iter()
        .filter(|node| allowed_ids.is_none_or(|ids| ids.contains(&node.id)))
        .map(|node| {
            format!(
                "ss://YWVzLTEyOC1nY206Zml4dHVyZQ@node-{}.fixture.invalid:443#{}",
                node.id,
                urlencoding::encode(&node.name)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

async fn mock_subscription(
    request: HttpRequest,
    bodies: web::Data<HashMap<String, String>>,
) -> HttpResponse {
    let source_id = request.match_info().query("source_id");
    match bodies.get(source_id) {
        Some(body) => HttpResponse::Ok().body(body.clone()),
        None => HttpResponse::NotFound().finish(),
    }
}

struct MockSubscriptions {
    origin: String,
    handle: actix_web::dev::ServerHandle,
}

impl MockSubscriptions {
    async fn start(fixture: &Fixture) -> Self {
        Self::start_with_node_ids(fixture, None).await
    }

    async fn start_with_node_ids(
        fixture: &Fixture,
        allowed_ids: Option<HashSet<String>>,
    ) -> Self {
        let bodies = web::Data::new(
            fixture
                .sources
                .iter()
                .filter(|source| source.kind == "subscription")
                .map(|source| {
                    (
                        source.id.clone(),
                        subscription_body(source, allowed_ids.as_ref()),
                    )
                })
                .collect::<HashMap<_, _>>(),
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let server = HttpServer::new(move || {
            App::new()
                .app_data(bodies.clone())
                .route("/{source_id}", web::get().to(mock_subscription))
        })
        .workers(1)
        .listen(listener)
        .unwrap()
        .run();
        let handle = server.handle();
        rt::spawn(server);
        Self { origin, handle }
    }

    async fn stop(self) {
        self.handle.stop(true).await;
    }
}

fn managed_sources(
    fixture: &Fixture,
    profile_name: &str,
    origin: &str,
    invalid_node_source: Option<&str>,
) -> Vec<ManagedSource> {
    let profile = &fixture.profiles[profile_name];
    profile
        .source_ids
        .iter()
        .map(|source_id| {
            let source = fixture
                .sources
                .iter()
                .find(|source| source.id == *source_id)
                .unwrap();
            let input = if invalid_node_source == Some(source_id) {
                "not-a-node-link".to_owned()
            } else if source.kind == "subscription" {
                format!("{origin}/{}", source.id)
            } else {
                source.nodes[0].uri.clone().unwrap()
            };
            ManagedSource {
                id: source.id.clone(),
                kind: match source.kind.as_str() {
                    "subscription" => SourceKind::Subscription,
                    "node" => SourceKind::Node,
                    other => panic!("unknown fixture source kind {other}"),
                },
                tags: source.tags.clone(),
                input,
                subscription: None,
            }
        })
        .collect()
}

async fn load_profile_for(personal: bool, target: &str) -> ExternalSettings {
    let mut args = TemplateArgs::default();
    args.request_params.target = Some(target.into());
    let path = if personal {
        "embedded://base/config/personal.ini"
    } else {
        "embedded://base/config/shared.ini"
    };
    ExternalSettings::load_from_file(path, &args).await.unwrap()
}

async fn load_profile(personal: bool) -> ExternalSettings {
    load_profile_for(personal, "clash").await
}

async fn convert_profile(
    profile: ExternalSettings,
    sources: Vec<ManagedSource>,
    extra_groups: Vec<ProxyGroupConfig>,
) -> Result<String, String> {
    convert_profile_mode(
        profile,
        sources,
        extra_groups,
        SubconverterTarget::Clash,
        false,
    )
    .await
}

async fn convert_profile_for(
    profile: ExternalSettings,
    sources: Vec<ManagedSource>,
    extra_groups: Vec<ProxyGroupConfig>,
    target: SubconverterTarget,
) -> Result<String, String> {
    convert_profile_mode(profile, sources, extra_groups, target, false).await
}

async fn convert_profile_mode(
    mut profile: ExternalSettings,
    sources: Vec<ManagedSource>,
    extra_groups: Vec<ProxyGroupConfig>,
    target: SubconverterTarget,
    nodelist: bool,
) -> Result<String, String> {
    let mut groups = profile.custom_proxy_groups.clone();
    groups.extend(extra_groups);
    let mut args = TemplateArgs::default();
    args.request_params.target = Some(target.to_str());
    args.local_vars = profile.tpl_args.take().unwrap_or_default();
    if target == SubconverterTarget::QuantumultX {
        args.node_list_url = Some("https://sub.example/phone?target=quanx&list=true".into());
        args.quanx_partitioned = !profile.node_policy.quanx_resources.is_empty();
    }

    let mut builder = SubconverterConfigBuilder::new();
    builder
        .target(target.clone())
        .managed_sources(sources)
        .node_policy(profile.node_policy.clone())
        .proxy_groups(groups)
        .ruleset_configs(profile.custom_rulesets)
        .enable_rule_generator(false)
        .nodelist(nodelist)
        .quanx_node_delivery(profile.quanx_node_delivery)
        .overwrite_original_rules(true)
        .clash_new_field_name(true)
        .rule_bases(RuleBases {
            clash_rule_base: profile.clash_rule_base,
            quanx_rule_base: profile.quanx_rule_base,
            ..Default::default()
        })
        .template_args(args)
        .append_info(false);
    subconverter(builder.build().unwrap())
        .await
        .map(|result| result.content)
}

fn pool_group(name: &str, pool: &str) -> ProxyGroupConfig {
    let mut group = ProxyGroupConfig::new(name.into(), ProxyGroupType::Select);
    group.proxies = vec![format!("!!POOL=^{pool}$")];
    group
}

struct Output {
    yaml: Value,
    id_by_name: HashMap<String, String>,
    name_by_id: HashMap<String, String>,
}

fn parse_output(content: &str) -> Output {
    let yaml: Value = serde_yaml::from_str(content).unwrap();
    let fixture_id_by_host = fixture()
        .sources
        .into_iter()
        .flat_map(|source| {
            let subscription = source.kind == "subscription";
            source.nodes.into_iter().map(move |node| {
                let host = if subscription {
                    format!("node-{}.fixture.invalid", node.id)
                } else {
                    url::Url::parse(node.uri.as_deref().unwrap())
                        .unwrap()
                        .host_str()
                        .unwrap()
                        .to_owned()
                };
                (host, node.id)
            })
        })
        .collect::<HashMap<_, _>>();
    let mut id_by_name = HashMap::new();
    let mut name_by_id = HashMap::new();
    for proxy in yaml["proxies"].as_sequence().unwrap() {
        let name = proxy["name"].as_str().unwrap().to_owned();
        let host = proxy["server"].as_str().unwrap();
        if let Some(id) = fixture_id_by_host.get(host) {
            id_by_name.insert(name.clone(), id.clone());
            name_by_id.insert(id.clone(), name);
        }
    }
    Output {
        yaml,
        id_by_name,
        name_by_id,
    }
}

fn group_ids(output: &Output, name: &str) -> HashSet<String> {
    output.yaml["proxy-groups"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|group| group["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("missing output proxy group {name}"))["proxies"]
        .as_sequence()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|name| output.id_by_name.get(name).cloned())
        .collect()
}

fn assert_group_selects_exactly(output: &Output, name: &str, expected: HashSet<String>) {
    let actual = group_ids(output, name);
    assert_eq!(actual, expected, "{name} selected unexpected nodes");
}

fn optional_group_ids(output: &Output, name: &str) -> Option<HashSet<String>> {
    output.yaml["proxy-groups"]
        .as_sequence()?
        .iter()
        .find(|group| group["name"].as_str() == Some(name))
        .map(|group| {
            group["proxies"]
                .as_sequence()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|name| output.id_by_name.get(name).cloned())
                .collect()
        })
}

fn fixture_ids(fixture: &Fixture, profile_name: &str, expectation: &str) -> HashSet<String> {
    let source_ids: HashSet<_> = fixture.profiles[profile_name]
        .source_ids
        .iter()
        .map(String::as_str)
        .collect();
    fixture
        .sources
        .iter()
        .filter(|source| source_ids.contains(source.id.as_str()))
        .flat_map(|source| &source.nodes)
        .filter(|node| node.expect == expectation)
        .map(|node| node.id.clone())
        .collect()
}

fn manual_group_name(profile: &ExternalSettings) -> &str {
    profile
        .custom_proxy_groups
        .iter()
        .find(|group| group.proxies.iter().any(|selector| selector == ".*"))
        .map(|group| group.name.as_str())
        .expect("profile has a Manual group")
}

#[actix_web::test]
async fn node_01_and_node_02_match_fixture_pools_and_manual_membership() {
    let fixture = fixture();
    let server = MockSubscriptions::start(&fixture).await;
    for (personal, profile_name) in [(true, "personal"), (false, "shared")] {
        let profile = load_profile(personal).await;
        let manual_name = manual_group_name(&profile).to_owned();
        let configured_groups = profile.custom_proxy_groups.clone();
        let groups = vec![
            pool_group("W3 Primary", "primary"),
            pool_group("W3 Backup", "backup"),
            pool_group("W3 Media", "media"),
            pool_group("W3 Individual", "individual"),
        ];
        let output = convert_profile(
            profile,
            managed_sources(&fixture, profile_name, &server.origin, None),
            groups,
        )
        .await
        .unwrap();
        let output = parse_output(&output);
        let manual = group_ids(&output, &manual_name);
        assert_eq!(manual.len(), fixture.profiles[profile_name].manual_count);
        assert_eq!(
            manual,
            fixture_ids(&fixture, profile_name, "primary")
                .into_iter()
                .chain(fixture_ids(&fixture, profile_name, "backup"))
                .chain(fixture_ids(&fixture, profile_name, "media"))
                .chain(fixture_ids(&fixture, profile_name, "individual"))
                .collect()
        );
        assert_eq!(
            group_ids(&output, "W3 Primary"),
            fixture_ids(&fixture, profile_name, "primary")
        );
        assert_eq!(
            group_ids(&output, "W3 Backup"),
            fixture_ids(&fixture, profile_name, "backup")
        );
        assert_eq!(
            group_ids(&output, "W3 Media"),
            fixture_ids(&fixture, profile_name, "media")
        );
        assert_eq!(
            group_ids(&output, "W3 Individual"),
            fixture_ids(&fixture, profile_name, "individual")
        );
        assert_eq!(
            output.name_by_id.keys().cloned().collect::<HashSet<_>>(),
            manual
        );
        let backup_ids = fixture_ids(&fixture, profile_name, "backup");
        let primary_ids = fixture_ids(&fixture, profile_name, "primary");
        for configured in &configured_groups {
            if configured.group_type != ProxyGroupType::Select
                && configured
                    .proxies
                    .iter()
                    .any(|selector| selector.contains("!!POOL=^primary$"))
            {
                let Some(members) = optional_group_ids(&output, &configured.name) else {
                    continue;
                };
                assert!(
                    members.is_subset(&primary_ids),
                    "{} contains non-primary nodes: {:?}",
                    configured.name,
                    members.intersection(&backup_ids).collect::<Vec<_>>()
                );
            }
        }
        for id in ["a05", "b02", "b03"] {
            assert!(backup_ids.contains(id));
            assert!(manual.contains(id));
            assert!(!primary_ids.contains(id));
        }
    }
    server.stop().await;
}

#[actix_web::test]
async fn route_01_global_and_overseas_keep_primary_as_the_first_effective_default() {
    let fixture = fixture();
    let server = MockSubscriptions::start_with_node_ids(
        &fixture,
        Some(HashSet::from(["a06".into(), "d01".into()])),
    )
    .await;
    for (personal, profile_name) in [(true, "personal"), (false, "shared")] {
        let mut sources = managed_sources(&fixture, profile_name, &server.origin, None);
        sources.retain(|source| matches!(source.id.as_str(), "a" | "d"));
        let output = parse_output(
            &convert_profile(
                load_profile(personal).await,
                sources,
                Vec::new(),
            )
            .await
            .unwrap(),
        );
        let primary_ids = fixture_ids(&fixture, profile_name, "primary");
        let available_primary = HashSet::from(["a06".to_owned()]);

        let group_names = if personal {
            ["Global", "Overseas"]
        } else {
            ["墙外", "海外"]
        };
        for group_name in group_names {
            let first = output.yaml["proxy-groups"]
                .as_sequence()
                .unwrap()
                .iter()
                .find(|group| group["name"].as_str() == Some(group_name))
                .unwrap()["proxies"]
                .as_sequence()
                .unwrap()
                .first()
                .and_then(Value::as_str)
                .unwrap_or_else(|| panic!("{group_name} has no effective default"));
            let first_ids = output
                .yaml["proxy-groups"]
                .as_sequence()
                .unwrap()
                .iter()
                .find(|group| group["name"].as_str() == Some(first))
                .map(|group| {
                    group["proxies"]
                        .as_sequence()
                        .unwrap()
                        .iter()
                        .filter_map(Value::as_str)
                        .filter_map(|name| output.id_by_name.get(name).cloned())
                        .collect::<HashSet<_>>()
                })
                .unwrap_or_else(|| {
                    output
                        .id_by_name
                        .get(first)
                        .cloned()
                        .into_iter()
                        .collect()
                });
            assert!(
                !first_ids.is_empty()
                    && first_ids.is_subset(&primary_ids)
                    && first_ids.is_subset(&available_primary),
                "{profile_name} {group_name} defaults to {first} with nodes {first_ids:?}"
            );
        }
    }
    server.stop().await;
}

#[actix_web::test]
async fn route_02_personal_and_shared_business_groups_select_exact_nodes() {
    let fixture = fixture();
    let server = MockSubscriptions::start(&fixture).await;

    let personal = parse_output(
        &convert_profile(
            load_profile(true).await,
            managed_sources(&fixture, "personal", &server.origin, None),
            Vec::new(),
        )
        .await
        .unwrap(),
    );
    assert_group_selects_exactly(&personal, "TikTok", HashSet::new());
    assert_group_selects_exactly(
        &personal,
        "Taiwan",
        HashSet::from(["a01".to_owned()]),
    );
    assert_group_selects_exactly(
        &personal,
        "PayPal",
        fixture_ids(&fixture, "personal", "primary"),
    );

    let shared = parse_output(
        &convert_profile(
            load_profile(false).await,
            managed_sources(&fixture, "shared", &server.origin, None),
            Vec::new(),
        )
        .await
        .unwrap(),
    );
    assert_group_selects_exactly(&shared, "TikTok", HashSet::new());
    server.stop().await;
}

#[actix_web::test]
async fn node_02_personal_maoxiong_policy_selects_only_media_nodes() {
    let fixture = fixture();
    let server = MockSubscriptions::start(&fixture).await;
    let profile = load_profile_for(true, "quanx").await;
    let output = convert_profile_for(
        profile,
        managed_sources(&fixture, "personal", &server.origin, None),
        Vec::new(),
        SubconverterTarget::QuantumultX,
    )
    .await
    .unwrap();
    let line = output
        .lines()
        .find(|line| line.starts_with("static=Maoxiong Emby,"))
        .expect("Personal Quantumult X base emits Maoxiong Emby");
    assert!(line.contains("resource-tag-regex=^media$"));
    assert!(output.contains("?resource=media, tag=media,"));
    let query = mysub::api::sub::SubconverterQuery {
        target: Some("quanx".into()),
        config: Some("embedded://base/config/personal.ini".into()),
        list: Some(true),
        quanx_resource: Some("media".into()),
        managed_sources: managed_sources(&fixture, "personal", &server.origin, None),
        ..Default::default()
    };
    {
        let mut current = mysub::Settings::current_mut();
        std::sync::Arc::make_mut(&mut *current).pref_path = "test-in-memory".into();
    }
    let media = mysub::api::sub::sub_process(None, query).await.unwrap();
    assert_eq!(media.status_code, 200, "{}", media.content);
    assert_eq!(media.content.lines().count(), 1);
    assert!(media.content.contains("node-a03.fixture.invalid"));
    server.stop().await;
}

#[actix_web::test]
async fn node_04_duplicate_names_and_node_05_personal_only_visibility_hold() {
    let fixture = fixture();
    let server = MockSubscriptions::start(&fixture).await;
    let personal = load_profile(true).await;
    let personal_manual_name = manual_group_name(&personal).to_owned();
    let personal_output = convert_profile(
        personal,
        managed_sources(&fixture, "personal", &server.origin, None),
        Vec::new(),
    )
    .await
    .unwrap();
    let personal_output = parse_output(&personal_output);
    let personal_manual = group_ids(&personal_output, &personal_manual_name);
    assert!(personal_manual.contains("a06"));
    assert!(personal_manual.contains("b04"));
    assert_ne!(
        personal_output.name_by_id.get("a06"),
        personal_output.name_by_id.get("b04")
    );
    assert!(personal_manual.contains("e01"));
    assert!(group_ids(&personal_output, "Global").contains("e01"));
    assert!(group_ids(&personal_output, "Overseas").contains("e01"));

    let shared = load_profile(false).await;
    let shared_manual_name = manual_group_name(&shared).to_owned();
    let shared_output = convert_profile(
        shared,
        managed_sources(&fixture, "shared", &server.origin, None),
        Vec::new(),
    )
    .await
    .unwrap();
    let shared_output = parse_output(&shared_output);
    assert!(!shared_output.name_by_id.contains_key("e01"));
    assert!(!group_ids(&shared_output, &shared_manual_name).contains("e01"));

    let shared_sources = managed_sources(&fixture, "shared", &server.origin, None);
    let nodelist_profile = load_profile(false).await;
    let nodelist = convert_profile_mode(
        nodelist_profile,
        shared_sources.clone(),
        Vec::new(),
        SubconverterTarget::Clash,
        true,
    )
    .await
    .unwrap();
    assert!(!nodelist.contains("node-e01.fixture.invalid"));
    assert!(!nodelist.contains("Home"));

    for target in [
        SubconverterTarget::Surge(5),
        SubconverterTarget::Surfboard,
        SubconverterTarget::Loon,
        SubconverterTarget::QuantumultX,
        SubconverterTarget::SingBox,
    ] {
        let profile = load_profile_for(false, &target.to_str()).await;
        let output =
            convert_profile_for(profile, shared_sources.clone(), Vec::new(), target.clone())
                .await
                .unwrap_or_else(|error| panic!("{}: {error}", target.to_str()));
        assert!(
            !output.contains("node-e01.fixture.invalid"),
            "{} exposes e01",
            target.to_str()
        );
        assert!(!output.contains("Home"), "{} exposes e01", target.to_str());
    }
    server.stop().await;
}

#[actix_web::test]
async fn personal_only_source_failure_does_not_affect_shared_profile() {
    let fixture = fixture();
    let server = MockSubscriptions::start(&fixture).await;
    let personal = load_profile(true).await;
    let personal_result = convert_profile(
        personal,
        managed_sources(&fixture, "personal", &server.origin, Some("e")),
        Vec::new(),
    )
    .await;
    let error = personal_result.unwrap_err();
    assert!(error.contains("source 5"), "{error}");

    let shared = load_profile(false).await;
    convert_profile(
        shared,
        managed_sources(&fixture, "shared", &server.origin, None),
        Vec::new(),
    )
    .await
    .unwrap();
    server.stop().await;
}
