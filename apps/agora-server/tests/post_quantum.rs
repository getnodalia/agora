//! The post-quantum hybrid suite, checked against a real server: new conversations use it when
//! every device can, an older device keeps a conversation classical, and nothing breaks either way.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use agora_e2e::Suite;
use agora_protocol::CreateInviteRequest;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use common::*;

async fn suite_of(person: &Person, channel: agora_core::ChannelId) -> Suite {
    let state = person.client.mls_state(channel, None).await.unwrap();
    let info = STANDARD.decode(state.group_info.unwrap()).unwrap();
    agora_e2e::group_info_suite(&info).unwrap()
}

async fn team(
    server: &Server,
) -> (
    Person,
    Person,
    agora_protocol::Workspace,
    agora_protocol::Channel,
) {
    let ana = Person::register(server, "ana").await;
    let ws = ana.create_workspace("Laboratorio").await.unwrap();
    let invite = ana
        .create_invite(
            ws.id,
            &CreateInviteRequest {
                max_uses: Some(5),
                expires_in_hours: None,
                role: None,
            },
        )
        .await
        .unwrap();
    let luis = Person::register(server, "luis").await;
    luis.join_workspace(&invite.code).await.unwrap();
    let general = ana.channels(ws.id).await.unwrap()[0].clone();
    (ana, luis, ws, general)
}

#[tokio::test]
async fn new_conversations_are_hybrid_and_every_device_reads_them() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, luis, ws, general) = team(&server).await;

    let first = ana.say(general.id, "primero, con ML-KEM").await;
    assert_eq!(suite_of(&ana, general.id).await, Suite::Hybrid);
    assert_eq!(luis.read(first).await.body, "primero, con ML-KEM");
    // A hybrid conversation is never offered an upgrade, and nothing is flagged.
    let security = ana.e2e.security(general.id).await;
    assert_eq!(security.suite, Some(Suite::Hybrid));
    assert!(!security.upgradable && !security.downgraded);
    assert_eq!(
        luis.e2e.members(general.id).await.len(),
        2,
        "both devices are in the hybrid group"
    );

    // A laptop joining later enters the hybrid group by external commit and reads on from then.
    let laptop = luis.another_device(&server).await;
    let next = ana.say(general.id, "después del portátil").await;
    assert_eq!(laptop.read(next).await.body, "después del portátil");

    // A direct message created now is hybrid too, added through hybrid key packages.
    let dm = ana.open_direct(ws.id, luis.user.id).await.unwrap();
    let hello = ana.say(dm.id, "hola en privado").await;
    assert_eq!(suite_of(&ana, dm.id).await, Suite::Hybrid);
    assert_eq!(luis.read(hello).await.body, "hola en privado");

    // Both stocks of key packages are on the server.
    let status = ana
        .client
        .register_device(&ana.e2e.public_key_base64())
        .await
        .unwrap();
    assert!(status.key_packages > 0 && status.key_packages_hybrid > 0);
    server.stop().await;
}

/// A device from before the hybrid suite: it registers and publishes classical key packages only.
async fn old_device(server: &Server, person: &Person) -> (agora_client::Client, Vec<u8>) {
    let (client, session) = server
        .anonymous()
        .login(
            &person.user.username,
            &format!("{}-test-password", person.user.username),
        )
        .await
        .unwrap();
    let mut device = agora_e2e::Device::new(session.user.id).unwrap();
    let key = device.public_key();
    client
        .register_device(&STANDARD.encode(&key))
        .await
        .unwrap();
    let packages = device.key_packages(Suite::Classic, 3).unwrap();
    client
        .publish_key_packages(packages.iter().map(|p| STANDARD.encode(p)).collect())
        .await
        .unwrap();
    (client, key)
}

#[tokio::test]
async fn an_older_device_keeps_the_conversation_classical() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, luis, _ws, general) = team(&server).await;
    let (old, old_key) = old_device(&server, &luis).await;

    let said = ana
        .say(general.id, "sin ML-KEM por el dispositivo viejo")
        .await;
    assert_eq!(suite_of(&ana, general.id).await, Suite::Classic);
    assert_eq!(
        luis.read(said).await.body,
        "sin ML-KEM por el dispositivo viejo"
    );

    // The server hands the older device a classical package, and never a hybrid one.
    let wanted = vec![STANDARD.encode(&old_key)];
    let hybrid = ana
        .client
        .claim_key_packages(general.id, wanted.clone(), Some(Suite::Hybrid.code()))
        .await
        .unwrap();
    assert!(hybrid.is_empty());
    let classic = ana
        .client
        .claim_key_packages(general.id, wanted, None)
        .await
        .unwrap();
    assert_eq!(classic.len(), 1);
    let package = STANDARD.decode(&classic[0].key_package).unwrap();
    assert_eq!(
        agora_e2e::inspect_key_package(&package).unwrap().1,
        Suite::Classic
    );
    drop(old);
    server.stop().await;
}

#[tokio::test]
async fn the_server_refuses_what_it_cannot_serve() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, _luis, _ws, general) = team(&server).await;
    let err = ana
        .client
        .claim_key_packages(general.id, Vec::new(), Some(0x7777))
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some(agora_protocol::ErrorCode::Invalid));

    // Each suite has its own room: filling the hybrid stock leaves the classical one alone.
    let mut device = agora_e2e::Device::new(ana.user.id).unwrap();
    let (client, session) = server
        .anonymous()
        .login("ana", &format!("{}-test-password", ana.user.username))
        .await
        .unwrap();
    assert_eq!(session.user.id, ana.user.id);
    client
        .register_device(&STANDARD.encode(device.public_key()))
        .await
        .unwrap();
    let hybrid = device.key_packages(Suite::Hybrid, 200).unwrap();
    client
        .publish_key_packages(hybrid.iter().map(|p| STANDARD.encode(p)).collect())
        .await
        .unwrap();
    let one_more = device.key_packages(Suite::Hybrid, 1).unwrap();
    assert!(client
        .publish_key_packages(vec![STANDARD.encode(&one_more[0])])
        .await
        .is_err());
    let classic = device.key_packages(Suite::Classic, 1).unwrap();
    let status = client
        .publish_key_packages(vec![STANDARD.encode(&classic[0])])
        .await
        .unwrap();
    assert_eq!((status.key_packages, status.key_packages_hybrid), (1, 200));
    server.stop().await;
}

#[tokio::test]
async fn a_server_can_require_post_quantum_conversations() {
    let server = Server::start_with(
        agora_server::config::Config {
            database: "sqlite::memory:".into(),
            require_post_quantum: true,
            ..Default::default()
        },
        0,
    )
    .await;
    let (ana, luis, ws, general) = team(&server).await;

    // Everyone can be hybrid: it works as usual.
    let said = ana.say(general.id, "híbrida por política").await;
    assert_eq!(suite_of(&ana, general.id).await, Suite::Hybrid);
    assert_eq!(luis.read(said).await.body, "híbrida por política");

    // An older device in the audience would force a classical group, which the server refuses
    // with a message that says what to do.
    let (old, _key) = old_device(&server, &luis).await;
    let dm = ana.open_direct(ws.id, luis.user.id).await.unwrap();
    let err = ana.e2e.sync(dm.id).await.unwrap_err().to_string();
    assert!(err.contains("post-quantum"), "{err}");
    drop(old);
    server.stop().await;
}

#[tokio::test]
async fn a_conversation_that_could_be_hybrid_says_so() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, luis, _ws, general) = team(&server).await;
    let (old, old_key) = old_device(&server, &luis).await;

    ana.say(general.id, "clásica por el dispositivo viejo")
        .await;
    let before = ana.e2e.security(general.id).await;
    assert_eq!(before.suite, Some(Suite::Classic));
    assert!(!before.upgradable, "an older device is still listed");
    assert!(!before.downgraded);

    // Once the older device is gone, every device that may read it could be hybrid.
    luis.client
        .remove_device(&STANDARD.encode(&old_key))
        .await
        .unwrap();
    ana.e2e.sync(general.id).await.unwrap();
    let after = ana.e2e.security(general.id).await;
    assert_eq!(after.suite, Some(Suite::Classic));
    assert!(after.upgradable);

    let _ = old;
    server.stop().await;
}

/// A stand-in server that answers like one that once accepted hybrid key packages and now
/// refuses them.
async fn refusing_server() -> String {
    use axum::routing::{post, put};
    use axum::{http::StatusCode, Json, Router};
    let prefix = agora_protocol::API_PREFIX;
    let app = Router::new()
        .route(
            &format!("{prefix}/devices/me"),
            put(|| async {
                Json(serde_json::json!({"key_packages": 100, "key_packages_hybrid": 0}))
            }),
        )
        .route(
            &format!("{prefix}/devices/me/key_packages"),
            post(|| async {
                (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"code": "invalid", "message": "not a valid key package"})),
                )
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    url
}

async fn open_against_refusing_server(floor: bool) -> bool {
    let url = refusing_server().await;
    let client = agora_client::Client::new(agora_client::parse_server_url(&url).unwrap()).unwrap();
    let user = agora_core::UserId(7);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("device.json");
    let mut device = blank_device(user);
    if floor {
        device.note_hybrid_accepted();
    }
    std::fs::write(&path, device.to_bytes().unwrap()).unwrap();
    let secure = agora_client::Secure::open(&client, user, Some(path))
        .await
        .unwrap();
    secure.downgraded().await
}

fn blank_device(user: agora_core::UserId) -> agora_e2e::Device {
    agora_e2e::Device::new(user).unwrap()
}

#[tokio::test]
async fn losing_hybrid_support_is_a_downgrade_only_if_it_was_there_before() {
    // Never accepted: an older server. Everything works, nothing to warn about.
    assert!(!open_against_refusing_server(false).await);
    // Accepted before, refused now: say so.
    assert!(open_against_refusing_server(true).await);
}
