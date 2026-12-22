use super::*;
use axum::{
    Router,
    body::Bytes,
    http::{HeaderMap, StatusCode, Uri},
    response::IntoResponse,
};
use landscape_common::domain::wan::link::{PortalHttpRequest, SessionIface, WanV4Lease};
use serde_json::json;
use std::net::Ipv4Addr;
use tokio::sync::mpsc;

use landscape_common::database::validator::ValidatableConfig;
use landscape_database::provider::LandscapeDBServiceProvider;

fn profile(base: &str) -> PortalProfile {
    serde_json::from_value(json!({
        "name":"test",
        "probe": {
            "request": {"method":"GET", "url":format!("{base}/check")},
            "online": {"t":"status", "code":204},
            "login_required": {"t":"status", "code":302},
            "extract": {"ssid":{"t":"location_query","key":"ssid"}}
        },
        "login": [
            {"name":"init","request":{"method":"GET","url":format!("{base}/init"),"query":{"ssid":"${probe.ssid}"}},
             "extract":{"zone":{"t":"json","path":"/zone"},"region":{"t":"header","name":"x-region"}}},
            {"name":"login","request":{"method":"POST","url":format!("{base}/login"),
                "headers":{"x-region":"${init.region}"},
                "body":{"t":"form","fields":{"user":"${username}","pw":"${password}","zone":"${init.zone}","ip":"${wan.ipv4}"}}},
             "expect":{"t":"json_eq","path":"/ok","value":true},
             "rejected":{"t":"json_eq","path":"/ok","value":false}}
        ],
        "keepalive":{"interval_secs":1,"step":{"name":"heartbeat","request":{"method":"POST","url":format!("{base}/heartbeat")}}},
        "logout":{"name":"logout","request":{"method":"POST","url":format!("{base}/logout")}}
    })).unwrap()
}

#[tokio::test]
async fn only_committed_workflow_changes_notify_all_subscribers() {
    let db = LandscapeDBServiceProvider::mem_test_db().await;
    let profiles = PortalProfileService::new(db.portal_profile_store());
    let mut saved = profiles.insert(profile("https://example.test")).await.unwrap();
    let mut a = profiles.subscribe();
    let mut b = profiles.subscribe();
    let mut stale = saved.clone();
    saved.name = "Renamed".into();
    saved.remark = Some("test".into());
    let mut current = profiles.update(saved).await.unwrap();
    stale.login[0].request.url = "https://example.test/stale".into();
    assert!(profiles.update(stale).await.is_err());
    assert!(matches!(a.try_recv(), Err(broadcast::error::TryRecvError::Empty)));
    current.login[0].request.url = "https://example.test/new".into();
    let updated = profiles.update(current).await.unwrap();
    assert_eq!(a.try_recv().unwrap(), updated.id);
    assert_eq!(b.try_recv().unwrap(), updated.id);
}

#[test]
fn rejects_dynamic_destinations_bad_steps_and_ambiguous_probes() {
    let valid = profile("https://example.test");
    valid.validate().unwrap();
    assert!(!format!("{valid:?}").contains("https://example.test"));
    let mut cfg = valid.clone();
    cfg.login[1].name = "init".into();
    assert!(cfg.validate().is_err());
    let mut cfg = valid.clone();
    cfg.login[0].request.url = "https://${probe.ssid}/".into();
    assert!(cfg.validate().is_err());
    let mut cfg = valid;
    let probe = &mut cfg.probe;
    probe.online = probe.login_required.clone();
    assert!(cfg.validate().is_err());
}

#[test]
fn renders_json_without_interpreting_remote_values_and_rejects_missing_variables() {
    let mut vars = Variables::default();
    vars.set("var", "a\"\n${password}".into());
    vars.set("password", "secret".into());
    let mut request: PortalHttpRequest = serde_json::from_value(json!({
        "url":"https://example.test","method":"POST",
        "body":{"t":"json","value":{"v":["${var}",true,3]}}
    }))
    .unwrap();
    let sent = vars.build(&request).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(sent.body()).unwrap(),
        json!({"v":["a\"\n${password}",true,3]})
    );
    request.query.insert("missing".into(), "${unknown}".into());
    assert_eq!(vars.build(&request).unwrap_err(), Failure::InvalidConfig);
}

struct Exchange {
    path: String,
    headers: HeaderMap,
    body: Bytes,
}

async fn start(
    probes: Vec<u16>,
    accepted: bool,
    heartbeat: StatusCode,
) -> (
    ServiceHandle,
    Arc<ArcSwap<PortalRuntime>>,
    mpsc::UnboundedReceiver<Exchange>,
    tokio::task::JoinHandle<()>,
) {
    let (tx, rx) = mpsc::unbounded_channel();
    let probes = Arc::new(std::sync::Mutex::new(probes.into_iter()));
    let app = Router::new().fallback(move |uri: Uri, headers: HeaderMap, body: Bytes| {
        let probes = probes.clone();
        let tx = tx.clone();
        async move {
            tx.send(Exchange { path: uri.to_string(), headers, body }).unwrap();
            match uri.path() {
                "/check" => {
                    let code = probes.lock().unwrap().next().unwrap_or(204);
                    (
                        StatusCode::from_u16(code).unwrap(),
                        [("location", "http://other.test/?ssid=A%26B")],
                    )
                        .into_response()
                }
                "/init" => (
                    [("set-cookie", "test=one; Path=/"), ("x-region", "west")],
                    axum::Json(json!({"zone":7})),
                )
                    .into_response(),
                "/heartbeat" => heartbeat.into_response(),
                "/login" => axum::Json(json!({"ok":accepted})).into_response(),
                _ => StatusCode::NO_CONTENT.into_response(),
            }
        }
    });
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let db = LandscapeDBServiceProvider::mem_test_db().await;
    let profiles = PortalProfileService::new(db.portal_profile_store());
    let profile = profiles
        .insert(profile(&format!("http://{}", listener.local_addr().unwrap())))
        .await
        .unwrap();
    let cfg: WanLinkPortalConfig = serde_json::from_value(json!({
        "profile_id": profile.id,
        "enable": true,
        "interval_secs": 3,
        "retry_interval_secs": 1,
        "credentials": {"username": "a&b", "password": "test+value"},
    }))
    .unwrap();
    assert!(!format!("{cfg:?}").contains("test+value"));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (link, _) = LinkStateHandle::new(None);
    link.session_up(
        SessionIface::new(1, "lo", None),
        Some(WanV4Lease::new(1, Ipv4Addr::LOCALHOST)),
    );
    let status = ServiceHandle::new();
    status.just_change_status(ServiceStatus::Staring);
    let runtime = Arc::new(ArcSwap::default());
    let join = tokio::spawn(run(link, 0, cfg, profiles, status.clone(), runtime.clone()));
    (status, runtime, rx, join)
}

async fn wait_for(runtime: &ArcSwap<PortalRuntime>, state: PortalRuntime) {
    timeout(Duration::from_secs(3), async {
        while **runtime.load() != state {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn login_uses_redirect_fields_and_cookie_then_verifies_keeps_alive_and_logs_out() {
    let (status, runtime, mut rx, join) = start(vec![302, 204], true, StatusCode::NO_CONTENT).await;
    wait_for(&runtime, PortalRuntime::Online).await;
    assert_eq!(rx.try_recv().unwrap().path, "/check");
    assert_eq!(rx.try_recv().unwrap().path, "/init?ssid=A%26B");
    let login = rx.try_recv().unwrap();
    assert_eq!(login.path, "/login");
    assert_eq!(login.headers["cookie"], "test=one");
    assert_eq!(login.headers["x-region"], "west");
    assert_eq!(login.body, "ip=127.0.0.1&pw=test%2Bvalue&user=a%26b&zone=7");
    assert_eq!(rx.try_recv().unwrap().path, "/check");
    let heartbeat = timeout(Duration::from_secs(2), rx.recv()).await.unwrap().unwrap();
    assert_eq!(heartbeat.path, "/heartbeat");
    status.stop_token().cancel();
    join.await.unwrap();
    assert_eq!(rx.try_recv().unwrap().path, "/logout");
    assert_eq!(**runtime.load(), PortalRuntime::Stopped);
}

#[tokio::test]
async fn online_and_unrecognized_responses_never_submit_credentials_or_logout() {
    for (code, state) in [(204, PortalRuntime::Online), (503, PortalRuntime::Retry)] {
        let (status, runtime, mut rx, join) = start(vec![code], true, StatusCode::NO_CONTENT).await;
        wait_for(&runtime, state).await;
        status.stop_token().cancel();
        join.await.unwrap();
        assert_eq!(rx.try_recv().unwrap().path, "/check");
        assert!(rx.try_recv().is_err());
    }
}

#[tokio::test]
async fn rejection_pauses_and_failed_verification_does_not_claim_online() {
    for (accepted, state) in [(false, PortalRuntime::Rejected), (true, PortalRuntime::Retry)] {
        let (status, runtime, mut rx, join) =
            start(vec![302, 302], accepted, StatusCode::NO_CONTENT).await;
        wait_for(&runtime, state).await;
        if !accepted {
            sleep(Duration::from_millis(1100)).await;
            assert_eq!(**runtime.load(), PortalRuntime::Rejected);
        }
        status.stop_token().cancel();
        join.await.unwrap();
        let mut paths = Vec::new();
        while let Ok(e) = rx.try_recv() {
            paths.push(e.path);
        }
        assert_eq!(paths.len(), if accepted { 4 } else { 3 });
    }
}

#[test]
fn portal_editor_example_validates_with_credentials_and_requires_prior_extractions() {
    let mut cfg: PortalProfile = serde_json::from_str(include_str!("example.json")).unwrap();
    cfg.validate().unwrap();
    cfg.login.swap(0, 1);
    assert!(cfg.validate().is_err());
}

#[tokio::test]
async fn heartbeat_failure_rechecks_connectivity_and_retains_our_cookie() {
    let (status, runtime, mut rx, join) =
        start(vec![302, 204, 204], true, StatusCode::SERVICE_UNAVAILABLE).await;
    wait_for(&runtime, PortalRuntime::Online).await;
    for expected in
        ["/check", "/init?ssid=A%26B", "/login", "/check", "/heartbeat", "/check", "/heartbeat"]
    {
        let sent = timeout(Duration::from_secs(2), rx.recv()).await.unwrap().unwrap();
        assert_eq!(sent.path, expected);
        if expected == "/heartbeat" {
            assert_eq!(sent.headers["cookie"], "test=one");
        }
    }
    status.stop_token().cancel();
    join.await.unwrap();
}
