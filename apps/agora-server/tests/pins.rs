//! Pinned messages (shared by a channel) and saved messages (private to a person): who may mark
//! what, who is told, and that deleting a message clears its marks.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use agora_protocol::{CreateInviteRequest, ErrorCode, ServerEvent};
use common::*;

async fn team(server: &Server) -> (Person, Person, agora_protocol::Workspace) {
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
    (ana, luis, ws)
}

#[tokio::test]
async fn a_pin_is_shared_with_the_channel_and_announced() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, luis, ws) = team(&server).await;
    let general = ana.channels(ws.id).await.unwrap()[0].clone();
    luis.join_channel(general.id).await.ok();
    let mut live = Live::open(&luis);
    live.ready().await;

    let message = ana.say(general.id, "El acta está en la nevera").await;
    ana.pin_message(message.id).await.unwrap();
    live.server_event(|e| match e {
        ServerEvent::PinsChanged { channel_id } if *channel_id == general.id => Some(()),
        _ => None,
    })
    .await;

    for who in [&ana, &luis] {
        let pins = who.pins(general.id).await.unwrap().pins;
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].message.id, message.id);
        assert_eq!(pins[0].pinned_by, Some(ana.user.id));
    }
    // Pinning twice changes nothing; the second person can take the pin off.
    ana.pin_message(message.id).await.unwrap();
    assert_eq!(ana.pins(general.id).await.unwrap().pins.len(), 1);
    luis.unpin_message(message.id).await.unwrap();
    assert!(ana.pins(general.id).await.unwrap().pins.is_empty());
    server.stop().await;
}

#[tokio::test]
async fn strangers_cannot_pin_read_pins_or_save() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, _luis, ws) = team(&server).await;
    let general = ana.channels(ws.id).await.unwrap()[0].clone();
    let message = ana.say(general.id, "privado").await;
    ana.pin_message(message.id).await.unwrap();
    let eva = Person::register(&server, "eva").await;

    for err in [
        eva.pin_message(message.id).await.err(),
        eva.unpin_message(message.id).await.err(),
        eva.save_message(message.id).await.err(),
        eva.pins(general.id).await.err(),
        eva.saved(ws.id).await.err(),
    ] {
        assert_eq!(err.and_then(|e| e.code()), Some(ErrorCode::NotFound));
    }
    assert_eq!(ana.pins(general.id).await.unwrap().pins.len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn saved_messages_are_private_and_follow_the_message() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, luis, ws) = team(&server).await;
    let general = ana.channels(ws.id).await.unwrap()[0].clone();
    luis.join_channel(general.id).await.ok();
    let first = ana.say(general.id, "uno").await;
    let second = ana.say(general.id, "dos").await;

    luis.save_message(first.id).await.unwrap();
    luis.save_message(second.id).await.unwrap();
    luis.save_message(second.id).await.unwrap();
    let saved = luis.saved(ws.id).await.unwrap().messages;
    // The one saved last comes first, and nobody else sees the list.
    assert_eq!(
        saved.iter().map(|m| m.id).collect::<Vec<_>>(),
        vec![second.id, first.id]
    );
    assert!(ana.saved(ws.id).await.unwrap().messages.is_empty());

    luis.unsave_message(first.id).await.unwrap();
    assert_eq!(luis.saved(ws.id).await.unwrap().messages.len(), 1);

    // Deleting a message clears its pin and every save of it.
    ana.pin_message(second.id).await.unwrap();
    ana.delete_message(second.id).await.unwrap();
    assert!(luis.saved(ws.id).await.unwrap().messages.is_empty());
    assert!(ana.pins(general.id).await.unwrap().pins.is_empty());
    server.stop().await;
}

#[tokio::test]
async fn a_channel_holds_a_bounded_number_of_pins() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, _luis, ws) = team(&server).await;
    let general = ana.channels(ws.id).await.unwrap()[0].clone();
    for n in 0..agora_core::limits::PINS_PER_CHANNEL_MAX {
        let m = ana.say(general.id, &format!("mensaje {n}")).await;
        ana.pin_message(m.id).await.unwrap();
    }
    let one_more = ana.say(general.id, "uno más").await;
    let err = ana.pin_message(one_more.id).await.unwrap_err();
    assert_eq!(err.code(), Some(ErrorCode::Invalid));
    server.stop().await;
}
