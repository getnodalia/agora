// SPDX-License-Identifier: MIT OR Apache-2.0
//! Profiles, pictures, custom status and notification levels against a real server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod common;

use agora_client::ClientError;
use agora_core::Role;
use agora_protocol::{
    CreateChannelRequest, Notify, Picture, ServerEvent, UpdateProfileRequest, UserStatus,
};
use common::*;

fn picture(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let image = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 120])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn status_of<T: std::fmt::Debug>(result: Result<T, ClientError>) -> u16 {
    match result {
        Err(ClientError::Api { status, .. }) => status,
        other => panic!("expected an answer from the server, got {other:?}"),
    }
}

#[tokio::test]
async fn a_profile_is_seen_by_colleagues_and_by_nobody_else() {
    let (dir, db) = temp_db("profiles");
    let server = Server::start(&db).await;
    let (ana, ana_user) = register(&server, "ana").await;
    let (luis, luis_user) = register(&server, "luis").await;
    let (stranger, _) = register(&server, "stranger").await;
    let ws = ana.create_workspace("Estudio").await.unwrap();
    server
        .state
        .store
        .add_member(ws.id, luis_user.id, Role::Member, 1)
        .await
        .unwrap();

    let user = ana
        .update_profile(&UpdateProfileRequest {
            display_name: "Ana García".into(),
            title: Some("Diseño de producto".into()),
            bio: Some("Tipografía y café.\nMadrid".into()),
            color: Some(3),
        })
        .await
        .unwrap();
    assert_eq!((user.color, user.avatar), (3, 0));
    let avatar = picture(256, 256, image::ImageFormat::Jpeg);
    let banner = picture(1200, 400, image::ImageFormat::Jpeg);
    let first = ana
        .set_picture(Picture::Avatar, Some(avatar.clone()))
        .await
        .unwrap();
    assert_ne!(first.avatar, 0);
    ana.set_picture(Picture::Banner, Some(banner.clone()))
        .await
        .unwrap();

    // Someone in the same workspace sees everything, and the member list carries the light part.
    let seen = luis.profile(ana_user.id).await.unwrap();
    assert_eq!(seen.title, "Diseño de producto");
    assert_eq!(seen.bio, "Tipografía y café.\nMadrid");
    assert_eq!(seen.user.display_name, "Ana García");
    assert_eq!(
        luis.picture(ana_user.id, Picture::Avatar).await.unwrap(),
        avatar
    );
    assert_eq!(
        luis.picture(ana_user.id, Picture::Banner).await.unwrap(),
        banner
    );
    let members = luis.members(ws.id).await.unwrap();
    let listed = members.iter().find(|m| m.user.id == ana_user.id).unwrap();
    assert_eq!(listed.user, seen.user);

    // Sharing nothing with someone, they do not exist.
    assert_eq!(status_of(stranger.profile(ana_user.id).await), 404);
    assert_eq!(
        status_of(stranger.picture(ana_user.id, Picture::Avatar).await),
        404
    );
    assert_eq!(
        status_of(stranger.picture(ana_user.id, Picture::Banner).await),
        404
    );
    assert_eq!(
        status_of(luis.profile(agora_core::UserId(9_999)).await),
        404
    );

    // An old client that only sends the name keeps the rest.
    ana.update_profile(&UpdateProfileRequest {
        display_name: "Ana".into(),
        title: None,
        bio: None,
        color: None,
    })
    .await
    .unwrap();
    let seen = luis.profile(ana_user.id).await.unwrap();
    assert_eq!(seen.title, "Diseño de producto");
    assert_eq!(seen.user.color, 3);

    // It survives a restart, and removing a picture removes it.
    let token = luis.token().unwrap().to_owned();
    drop((ana, luis, stranger));
    server.stop().await;
    let server = Server::start(&db).await;
    let luis = server.anonymous().with_token(token);
    assert_eq!(
        luis.picture(ana_user.id, Picture::Avatar).await.unwrap(),
        avatar
    );
    let own = luis.set_picture(Picture::Avatar, None).await.unwrap();
    assert_eq!(own.avatar, 0);
    assert_eq!(
        status_of(luis.picture(luis_user.id, Picture::Avatar).await),
        404
    );
    server.stop().await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn pictures_and_text_are_checked() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, _) = register(&server, "ana").await;
    let png = picture(512, 512, image::ImageFormat::Png);
    let mut cut = picture(200, 200, image::ImageFormat::Png);
    cut.truncate(cut.len() / 2);
    for bad in [
        Vec::new(),
        b"<svg onload=alert(1)>".to_vec(),
        cut,
        picture(513, 100, image::ImageFormat::Jpeg),
    ] {
        assert_eq!(
            status_of(ana.set_picture(Picture::Avatar, Some(bad)).await),
            400
        );
    }
    assert_eq!(
        status_of(
            ana.set_picture(
                Picture::Banner,
                Some(picture(1500, 601, image::ImageFormat::Jpeg))
            )
            .await
        ),
        400
    );
    assert_eq!(
        status_of(
            ana.set_picture(Picture::Banner, Some(vec![0; 512 * 1024 + 1]))
                .await
        ),
        413
    );
    if png.len() <= agora_core::limits::AVATAR_MAX_BYTES {
        ana.set_picture(Picture::Avatar, Some(png)).await.unwrap();
    }
    let with = |title: &str, bio: &str, color: u8| UpdateProfileRequest {
        display_name: "Ana".into(),
        title: Some(title.into()),
        bio: Some(bio.into()),
        color: Some(color),
    };
    for bad in [
        with(&"x".repeat(81), "", 0),
        with("dos\nlíneas", "", 0),
        with("", &"x".repeat(401), 0),
        with("", "\u{202E}al revés", 0),
        with("", "", 6),
    ] {
        assert_eq!(status_of(ana.update_profile(&bad).await), 400);
    }
}

#[tokio::test]
async fn a_status_reaches_colleagues_at_once() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, ana_user) = register(&server, "ana").await;
    let (luis, luis_user) = register(&server, "luis").await;
    let (stranger, _) = register(&server, "stranger").await;
    let ws = ana.create_workspace("Estudio").await.unwrap();
    server
        .state
        .store
        .add_member(ws.id, luis_user.id, Role::Member, 1)
        .await
        .unwrap();
    let mut luis_events = Live::open(&luis);
    let mut stranger_events = Live::open(&stranger);
    luis_events.ready().await;
    stranger_events.ready().await;
    let status = UserStatus {
        emoji: "🎧".into(),
        text: "Concentrada".into(),
        until: Some(4_102_444_800_000),
        busy: true,
    };
    ana.set_status(Some(status.clone())).await.unwrap();
    let user = luis_events
        .server_event(|e| match e {
            ServerEvent::ProfileChanged { user } => Some(user.clone()),
            _ => None,
        })
        .await;
    assert_eq!(user.id, ana_user.id);
    assert_eq!(user.status_at(0), Some(&status));
    assert_eq!(user.status_at(4_102_444_800_000), None);
    stranger_events
        .assert_none(std::time::Duration::from_millis(300), |e| {
            matches!(e, ServerEvent::ProfileChanged { .. })
        })
        .await;
    let cleared = ana.set_status(None).await.unwrap();
    assert_eq!(cleared.status, None);
    let long = UserStatus {
        text: "x".repeat(81),
        ..UserStatus::default()
    };
    assert_eq!(status_of(ana.set_status(Some(long)).await), 400);
}

#[tokio::test]
async fn each_member_chooses_what_notifies_them() {
    let server = Server::start("sqlite::memory:").await;
    let (ana, _) = register(&server, "ana").await;
    let (luis, luis_user) = register(&server, "luis").await;
    let (stranger, _) = register(&server, "stranger").await;
    let ws = ana.create_workspace("Estudio").await.unwrap();
    server
        .state
        .store
        .add_member(ws.id, luis_user.id, Role::Member, 1)
        .await
        .unwrap();
    let general = ana.channels(ws.id).await.unwrap().remove(0);
    assert_eq!(general.notify, Notify::All);
    let mine = luis.set_notify(general.id, Notify::Mentions).await.unwrap();
    assert_eq!(mine.notify, Notify::Mentions);
    // It is his choice alone.
    assert_eq!(
        ana.channels(ws.id).await.unwrap().remove(0).notify,
        Notify::All
    );
    let secret = ana
        .create_channel(
            ws.id,
            &CreateChannelRequest {
                name: "secreto".into(),
                topic: String::new(),
                private: true,
            },
        )
        .await
        .unwrap();
    for who in [&luis, &stranger] {
        assert_eq!(
            status_of(who.set_notify(secret.id, Notify::Nothing).await),
            404
        );
    }
}
