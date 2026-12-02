//! Running a workspace and an account: renaming, roles, removing people, leaving, and deleting
//! an account.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use agora_core::Role;
use agora_protocol::{CreateInviteRequest, ErrorCode, ServerEvent};
use common::*;

async fn join(server: &Server, ws: agora_core::WorkspaceId, owner: &Person, name: &str) -> Person {
    let invite = owner
        .create_invite(
            ws,
            &CreateInviteRequest {
                max_uses: Some(5),
                expires_in_hours: None,
                role: None,
            },
        )
        .await
        .unwrap();
    let person = Person::register(server, name).await;
    person.join_workspace(&invite.code).await.unwrap();
    person
}

#[tokio::test]
async fn admins_rename_and_manage_only_members_and_guests() {
    let server = Server::start("sqlite::memory:").await;
    let ana = Person::register(&server, "ana").await;
    let ws = ana.create_workspace("Laboratorio").await.unwrap();
    let luis = join(&server, ws.id, &ana, "luis").await;
    let eva = join(&server, ws.id, &ana, "eva").await;

    // A plain member can neither rename nor change roles.
    for err in [
        luis.rename_workspace(ws.id, "Otro").await.err(),
        luis.set_member_role(ws.id, eva.user.id, Role::Admin)
            .await
            .err(),
    ] {
        assert_eq!(err.and_then(|e| e.code()), Some(ErrorCode::Forbidden));
    }

    ana.set_member_role(ws.id, luis.user.id, Role::Admin)
        .await
        .unwrap();
    let renamed = luis.rename_workspace(ws.id, "Taller").await.unwrap();
    assert_eq!(renamed.name, "Taller");
    assert_eq!(ana.workspaces().await.unwrap()[0].name, "Taller");

    // An admin manages members and guests, not admins or owners, and not themselves.
    luis.set_member_role(ws.id, eva.user.id, Role::Guest)
        .await
        .unwrap();
    for err in [
        luis.set_member_role(ws.id, eva.user.id, Role::Admin)
            .await
            .err(),
        luis.set_member_role(ws.id, ana.user.id, Role::Member)
            .await
            .err(),
        luis.remove_member(ws.id, ana.user.id).await.err(),
    ] {
        assert_eq!(err.and_then(|e| e.code()), Some(ErrorCode::Forbidden));
    }
    let own = luis
        .set_member_role(ws.id, luis.user.id, Role::Member)
        .await
        .unwrap_err();
    assert_eq!(own.code(), Some(ErrorCode::Invalid));
    server.stop().await;
}

#[tokio::test]
async fn removing_someone_closes_the_workspace_to_them_and_tells_everyone() {
    let server = Server::start("sqlite::memory:").await;
    let ana = Person::register(&server, "ana").await;
    let ws = ana.create_workspace("Laboratorio").await.unwrap();
    let luis = join(&server, ws.id, &ana, "luis").await;
    let eva = join(&server, ws.id, &ana, "eva").await;
    let mut luis_live = Live::open(&luis);
    luis_live.ready().await;
    let mut eva_live = Live::open(&eva);
    eva_live.ready().await;

    ana.remove_member(ws.id, eva.user.id).await.unwrap();
    eva_live
        .server_event(|e| match e {
            ServerEvent::WorkspaceRemoved { workspace_id } if *workspace_id == ws.id => Some(()),
            _ => None,
        })
        .await;
    luis_live
        .server_event(|e| match e {
            ServerEvent::WorkspaceChanged { workspace_id } if *workspace_id == ws.id => Some(()),
            _ => None,
        })
        .await;
    assert!(eva.workspaces().await.unwrap().is_empty());
    assert_eq!(
        eva.channels(ws.id).await.unwrap_err().code(),
        Some(ErrorCode::NotFound)
    );
    let members = ana.members(ws.id).await.unwrap();
    assert!(members.iter().all(|m| m.user.id != eva.user.id));
    server.stop().await;
}

#[tokio::test]
async fn the_last_owner_cannot_leave_but_a_second_one_can() {
    let server = Server::start("sqlite::memory:").await;
    let ana = Person::register(&server, "ana").await;
    let ws = ana.create_workspace("Laboratorio").await.unwrap();
    let luis = join(&server, ws.id, &ana, "luis").await;

    let stuck = ana.remove_member(ws.id, ana.user.id).await.unwrap_err();
    assert_eq!(stuck.code(), Some(ErrorCode::Forbidden));

    ana.set_member_role(ws.id, luis.user.id, Role::Owner)
        .await
        .unwrap();
    ana.remove_member(ws.id, ana.user.id).await.unwrap();
    assert!(ana.workspaces().await.unwrap().is_empty());
    let members = luis.members(ws.id).await.unwrap();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].role, Role::Owner);
    server.stop().await;
}

#[tokio::test]
async fn deleting_an_account_needs_the_password_and_keeps_the_messages() {
    let server = Server::start("sqlite::memory:").await;
    let ana = Person::register(&server, "ana").await;
    let ws = ana.create_workspace("Laboratorio").await.unwrap();
    let luis = join(&server, ws.id, &ana, "luis").await;
    let general = ana.channels(ws.id).await.unwrap()[0].clone();
    luis.say(general.id, "Me voy mañana").await;

    // The wrong password and the wrong confirmation both refuse.
    let wrong_password = luis.delete_account("not-the-password", "luis").await;
    assert_eq!(
        wrong_password.unwrap_err().code(),
        Some(ErrorCode::Unauthenticated)
    );
    let wrong_name = luis
        .delete_account("luis-test-password", "otro")
        .await
        .unwrap_err();
    assert_eq!(wrong_name.code(), Some(ErrorCode::Invalid));
    // Someone who is the only owner of a workspace has to hand it over first.
    let owner = ana
        .delete_account("ana-test-password", "ana")
        .await
        .unwrap_err();
    assert_eq!(owner.code(), Some(ErrorCode::Forbidden));

    luis.delete_account("luis-test-password", "luis")
        .await
        .unwrap();
    // The session is gone, the workspace no longer lists them, and the text they wrote stays under
    // a neutral name.
    assert!(luis.me().await.unwrap_err().is_unauthenticated());
    assert!(ana
        .members(ws.id)
        .await
        .unwrap()
        .iter()
        .all(|m| m.user.username != "luis"));
    let page = ana.history(general.id).await;
    let author = &page.messages.last().unwrap().author;
    assert_eq!(author.display_name, "Deleted account");
    assert_ne!(author.username, "luis");
    // The username is free again, and the old password no longer opens anything.
    assert!(server
        .anonymous()
        .login("luis", "luis-test-password")
        .await
        .is_err());
    Person::register(&server, "luis").await;
    server.stop().await;
}
