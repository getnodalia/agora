// SPDX-License-Identifier: MIT OR Apache-2.0
//! Fills a local Ágora server with a demo team, for screenshots and for trying the app: three
//! people (Ana, Luis and Marta), a workspace with channels, threads, reactions and mentions, and
//! a direct message, all encrypted end to end like real ones.
//!
//! ```sh
//! cargo run -p agora-server &                      # http://127.0.0.1:7878, open registration
//! cargo run -p agora-server -- init-token           # prints the setup token for the first account
//! AGORA_INIT_TOKEN=<token> AGORA_DESKTOP_DIR=/tmp/agora-demo cargo run -p agora-desktop --example demo
//! AGORA_DESKTOP_DIR=/tmp/agora-demo cargo run -p agora-desktop   # sign in as `ana`
//! ```
//!
//! Every account's password is `demo-password-1`. Run it against a fresh database: the
//! usernames must be free.

use std::error::Error;
use std::path::PathBuf;

use agora_client::{new_nonce, Client, Secure};
use agora_core::{ChannelId, MessageId, Role, UserId};
use agora_protocol::{CreateChannelRequest, CreateInviteRequest, RegisterRequest};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const PASSWORD: &str = "demo-password-1";

struct Person {
    client: Client,
    secure: Secure,
    id: UserId,
}

fn dir() -> Option<PathBuf> {
    std::env::var_os("AGORA_DESKTOP_DIR").map(PathBuf::from)
}

fn device(server: &str, user: UserId, who: &str) -> Option<PathBuf> {
    let host: String = server
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    // Ana's device goes where the desktop app looks for it; the others are kept beside it.
    let name = if who == "ana" {
        format!("device-{host}-{}.json", user.0)
    } else {
        format!("demo-{who}.json")
    };
    Some(dir()?.join(name))
}

async fn register(
    server: &Client,
    username: &str,
    name: &str,
    code: Option<String>,
) -> Result<Person> {
    let (client, session) = server
        .register(&RegisterRequest {
            username: username.to_string(),
            display_name: name.to_string(),
            password: PASSWORD.to_string(),
            invite_code: code,
        })
        .await?;
    let id = session.user.id;
    let path = device(client.base().as_str(), id, username);
    let secure = Secure::open(&client, id, path).await?;
    Ok(Person { client, secure, id })
}

async fn say(
    who: &Person,
    channel: ChannelId,
    body: &str,
    thread: Option<MessageId>,
    mentions: &[UserId],
) -> Result<MessageId> {
    let message = who
        .secure
        .post(channel, body, &new_nonce(), thread, mentions.to_vec())
        .await?;
    Ok(message.id)
}

/// A quiet dusk: a soft sky, a low sun and three layers of hills, as PNG bytes.
fn calm_landscape(width: u32, height: u32) -> Result<Vec<u8>> {
    let mut image = image::RgbImage::new(width, height);
    let (w, h) = (width as f32, height as f32);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (x as f32 / w, y as f32 / h);
            let mut rgb = mix([247.0, 214.0, 176.0], [128.0, 150.0, 196.0], fy * 1.4);
            let sun = ((fx - 0.68).powi(2) * (w / h).powi(2) + (fy - 0.42).powi(2)).sqrt();
            if sun < 0.09 {
                rgb = [255.0, 244.0, 224.0];
            } else if sun < 0.16 {
                rgb = mix(rgb, [255.0, 236.0, 205.0], (0.16 - sun) / 0.07 * 0.55);
            }
            let hills = [
                (0.62, 0.05, 6.0, 0.0, [118.0, 130.0, 168.0]),
                (0.72, 0.06, 4.0, 1.3, [86.0, 104.0, 146.0]),
                (0.84, 0.05, 3.0, 2.6, [52.0, 72.0, 112.0]),
            ];
            for (base, amp, freq, phase, tone) in hills {
                let edge = base + amp * (fx * freq + phase).sin();
                if fy > edge {
                    rgb = tone;
                }
            }
            image.put_pixel(x, y, image::Rgb([rgb[0] as u8, rgb[1] as u8, rgb[2] as u8]));
        }
    }
    let mut out = Vec::new();
    image.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)?;
    Ok(out)
}

#[tokio::main]
async fn main() -> Result<()> {
    let base = std::env::var("AGORA_SERVER").unwrap_or_else(|_| "http://127.0.0.1:7878".into());
    let server = Client::new(base.parse()?)?;

    let setup = std::env::var("AGORA_INIT_TOKEN").ok();
    let ana = register(&server, "ana", "Ana García", setup).await?;
    let ws = ana.client.create_workspace("Nodalia Studio").await?.id;
    let invite = ana
        .client
        .create_invite(
            ws,
            &CreateInviteRequest {
                max_uses: Some(2),
                expires_in_hours: Some(24),
                role: Some(Role::Member),
            },
        )
        .await?;
    let luis = register(&server, "luis", "Luis Romero", Some(invite.code.clone())).await?;
    let marta = register(&server, "marta", "Marta Iglesias", Some(invite.code)).await?;

    let channel = |name: &str, topic: &str, private: bool| CreateChannelRequest {
        name: name.to_string(),
        topic: topic.to_string(),
        private,
    };
    // A new workspace starts with its own #general; find it rather than creating another.
    let general = ana
        .client
        .channels(ws)
        .await?
        .into_iter()
        .find(|c| c.name == "general")
        .ok_or("the workspace has no #general")?
        .id;
    let launch = ana
        .client
        .create_channel(ws, &channel("launch", "The 1.0 launch, day by day", false))
        .await?
        .id;
    let design = ana
        .client
        .create_channel(ws, &channel("design", "Layouts, icons and colour", false))
        .await?
        .id;
    // Joined by nobody else yet: shows up in the quick switcher as a channel to join.
    ana.client
        .create_channel(ws, &channel("watercooler", "Anything but work", false))
        .await?;
    for c in [general, launch, design] {
        luis.client.join_channel(c).await?;
        marta.client.join_channel(c).await?;
    }

    // General.
    say(&marta, general, "Good morning, everyone ☀", None, &[]).await?;
    let welcome = say(
        &ana,
        general,
        "Welcome to the new workspace. Say hi and pick a channel: **#launch** is where the 1.0 work happens.",
        None,
        &[],
    )
    .await?;
    let hi = say(&luis, general, "Hi! Glad to be here 🎉", None, &[]).await?;
    ana.client.react(hi, "🎉").await?;
    marta.client.react(hi, "👍").await?;
    luis.client.react(welcome, "👍").await?;
    marta.client.react(welcome, "🔥").await?;

    // Launch, with a thread.
    let question = say(
        &luis,
        launch,
        "The beta is ready. @ana can you review the release notes before Friday?",
        None,
        &[ana.id],
    )
    .await?;
    say(
        &ana,
        launch,
        "Yes. @marta is the draft in the docs folder? I will read it tonight.",
        Some(question),
        &[marta.id],
    )
    .await?;
    say(
        &marta,
        launch,
        "It is. Two sections left: _fixes_ and _screenshots_.",
        Some(question),
        &[],
    )
    .await?;
    let plan = say(
        &marta,
        launch,
        "Plan for the week:\n> Mon: feature freeze\n> Wed: release candidate\n> Fri: public launch",
        None,
        &[],
    )
    .await?;
    ana.client.react(plan, "✅").await?;
    luis.client.react(plan, "🚀").await?;
    say(
        &ana,
        launch,
        "Here is the command that builds every package:\n```sh\ncargo xtask ci && cargo build --release\n```",
        None,
        &[],
    )
    .await?;

    // Design.
    say(
        &marta,
        design,
        "Moodboard for the launch page is up. Warm greys, one green accent.",
        None,
        &[],
    )
    .await?;
    let logo = say(
        &luis,
        design,
        "Does the new icon still read at 16 px?",
        None,
        &[],
    )
    .await?;
    ana.client.react(logo, "👀").await?;
    // A picture, drawn here so the demo needs no files: it shows as a preview in the message.
    let picture = calm_landscape(1280, 800)?;
    luis.secure
        .send_file(
            design,
            "icon-mood.png",
            "image/png",
            &picture,
            "Mood for the icon: calm, warm, a little sun.",
            &new_nonce(),
            None,
            None,
        )
        .await?;

    // A direct message.
    let direct = ana.client.open_direct(ws, marta.id).await?.id;
    say(
        &marta,
        direct,
        "Do you have a minute to look at the pricing page copy?",
        None,
        &[],
    )
    .await?;
    say(&ana, direct, "Sure, send it over.", None, &[]).await?;

    println!("Demo ready: sign in as `ana` with password `{PASSWORD}`.");
    Ok(())
}
