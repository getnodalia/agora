//! What an end-to-end encrypted message carries besides plain text: a file, or a copy of earlier
//! messages shared with someone who joined later.
//!
//! The server never sees these: they are the plaintext of an encrypted message. A message that
//! is not one of them is ordinary text in [`crate::format`].

use serde::{Deserialize, Serialize};

/// Starts a message that carries a file. The private-use character keeps typed text from
/// matching by accident (and a message that only looks like one still has to parse).
pub const FILE_PREFIX: &str = "\u{E000}agora-file:";
/// Starts a message that carries earlier messages for someone who joined later.
pub const HISTORY_PREFIX: &str = "\u{E000}agora-history:";

/// The longest file name kept, in characters.
pub const FILE_NAME_MAX: usize = 255;
/// The most messages one history share carries.
pub const HISTORY_MAX: usize = 100;

/// A file sent in a message: where the server keeps its ciphertext, and the key that opens it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// The id the server gave the encrypted upload.
    pub file: i64,
    /// The name it had on the sender's computer, without folders.
    pub name: String,
    /// Its size before encryption, in bytes.
    pub size: u64,
    /// Its media type, when the sender knew it (`image/png`), else empty.
    #[serde(default)]
    pub mime: String,
    /// The AES-256-GCM key, base64. Only devices that can read the message see it.
    pub key: String,
    /// Set when the file is a voice message. A client that does not know them shows a sound file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

/// What a voice message shows before it is played.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    pub duration_ms: u64,
    /// How loud it is along its length, 0 to 255, at most [`WAVEFORM_MAX`] values.
    #[serde(default)]
    pub waveform: Vec<u8>,
}

/// A question with its answers. It travels as readable text (see [`Poll::text`]), so a client that
/// does not know polls shows the question and the numbered answers; a vote is the answer's number
/// as a reaction. The server sees how many people chose each number, never what it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poll {
    pub question: String,
    pub options: Vec<String>,
    /// People may choose more than one answer.
    pub multiple: bool,
}

/// The numbers of a poll's answers: what marks each line, and the reaction that votes for it.
pub const POLL_MARKS: [&str; 10] = ["①", "②", "③", "④", "⑤", "⑥", "⑦", "⑧", "⑨", "⑩"];
const POLL_START: &str = "📊 **";
const POLL_MULTIPLE: &str = " ☑";
/// The most values a voice message's waveform keeps.
pub const WAVEFORM_MAX: usize = 96;
/// The longest a voice message can say it is (a day), so a hostile one cannot overflow the clock.
const VOICE_MAX_MS: u64 = 24 * 60 * 60 * 1000;

impl Poll {
    /// The message that asks it, or `None` when it has no question or not 2 to 10 answers.
    pub fn text(&self) -> Option<String> {
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let question = clean(&self.question).replace("**", "");
        let options: Vec<String> = self
            .options
            .iter()
            .map(|o| clean(o))
            .filter(|o| !o.is_empty())
            .collect();
        if question.is_empty() || !(2..=POLL_MARKS.len()).contains(&options.len()) {
            return None;
        }
        let mut text = format!("{POLL_START}{question}**");
        if self.multiple {
            text.push_str(POLL_MULTIPLE);
        }
        for (mark, option) in POLL_MARKS.iter().zip(&options) {
            text.push_str(&format!("\n{mark} {option}"));
        }
        Some(text)
    }

    /// Read a poll back. Text that only resembles one stays text.
    pub fn parse(text: &str) -> Option<Poll> {
        let mut lines = text.lines();
        let head = lines.next()?.strip_prefix(POLL_START)?;
        let (head, multiple) = match head.strip_suffix(POLL_MULTIPLE) {
            Some(head) => (head, true),
            None => (head, false),
        };
        let question = head.strip_suffix("**")?;
        if question.trim().is_empty() || question.contains("**") {
            return None;
        }
        let mut options = Vec::new();
        for line in lines {
            let mark = POLL_MARKS.get(options.len())?;
            let option = line.strip_prefix(mark)?.strip_prefix(' ')?.trim();
            if option.is_empty() {
                return None;
            }
            options.push(option.to_owned());
        }
        (options.len() >= 2).then(|| Poll {
            question: question.to_owned(),
            options,
            multiple,
        })
    }
}

/// One message in a history share, as the sharer's device read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedMessage {
    pub author: String,
    pub at: i64,
    pub body: String,
}

/// What a message's decrypted text is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content<'a> {
    Text(&'a str),
    File {
        attachment: Attachment,
        caption: &'a str,
    },
    History(Vec<SharedMessage>),
    Poll(Poll),
}

/// The text of a message carrying `attachment`, with an optional caption after it.
pub fn file_message(attachment: &Attachment, caption: &str) -> String {
    let json = serde_json::to_string(attachment).unwrap_or_default();
    if caption.is_empty() {
        format!("{FILE_PREFIX}{json}")
    } else {
        format!("{FILE_PREFIX}{json}\n{caption}")
    }
}

/// The text of a message sharing the newest of `messages` with people who joined later: at most
/// [`HISTORY_MAX`], and as many as fit in one message.
pub fn history_message(messages: &[SharedMessage]) -> String {
    let mut start = messages.len().saturating_sub(HISTORY_MAX);
    loop {
        let kept = messages.get(start..).unwrap_or_default();
        let text = format!(
            "{HISTORY_PREFIX}{}",
            serde_json::to_string(kept).unwrap_or_default()
        );
        if text.chars().count() <= crate::limits::MESSAGE_MAX_CHARS || start >= messages.len() {
            return text;
        }
        start += 1;
    }
}

/// Read what a decrypted message carries. Anything malformed is shown as the text it is.
pub fn parse(body: &str) -> Content<'_> {
    if let Some(rest) = body.strip_prefix(FILE_PREFIX) {
        let (json, caption) = rest.split_once('\n').unwrap_or((rest, ""));
        if let Ok(mut attachment) = serde_json::from_str::<Attachment>(json) {
            attachment.name = safe_file_name(&attachment.name);
            if let Some(voice) = &mut attachment.voice {
                voice.waveform.truncate(WAVEFORM_MAX);
                voice.duration_ms = voice.duration_ms.min(VOICE_MAX_MS);
            }
            return Content::File {
                attachment,
                caption,
            };
        }
    } else if let Some(json) = body.strip_prefix(HISTORY_PREFIX) {
        if let Ok(mut messages) = serde_json::from_str::<Vec<SharedMessage>>(json) {
            messages.truncate(HISTORY_MAX);
            return Content::History(messages);
        }
    } else if let Some(poll) = Poll::parse(body) {
        return Content::Poll(poll);
    }
    Content::Text(body)
}

/// A short line for notifications and lists: the file's name, or the text itself.
pub fn preview(body: &str) -> String {
    match parse(body) {
        Content::Text(text) => text.to_owned(),
        Content::Poll(poll) => format!("📊 {}", poll.question),
        Content::File {
            attachment: Attachment {
                voice: Some(voice), ..
            },
            ..
        } => format!("🎤 {}", human_duration(voice.duration_ms)),
        Content::File {
            attachment,
            caption: "",
        } => format!("📎 {}", attachment.name),
        Content::File {
            attachment,
            caption,
        } => format!("📎 {} · {caption}", attachment.name),
        Content::History(messages) => format!("🕘 {}", messages.len()),
    }
}

/// A file name that is safe to show and to save: no folders, no control characters, no
/// leading dots, at most [`FILE_NAME_MAX`] characters, and never empty.
pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(FILE_NAME_MAX)
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim();
    if cleaned.is_empty() {
        "file".to_owned()
    } else {
        cleaned.to_owned()
    }
}

/// A length for people: `0:07`, `12:30`, `1:02:03`.
pub fn human_duration(ms: u64) -> String {
    let seconds = ms / 1000;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The start of a message that answers `body`, written by `author`: a quoted line every client
/// shows as a quote. Marks and `@` are dropped, so quoting someone never mentions them again.
pub fn quote(author: &str, body: &str) -> String {
    let line = |s: &str, max: usize| {
        let mut out = String::new();
        for (n, c) in s
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !matches!(c, '*' | '`' | '~' | '_' | '@' | '\u{E000}'))
            .enumerate()
        {
            if n >= max {
                out.push('…');
                break;
            }
            out.push(c);
        }
        out
    };
    // Answering an answer quotes what the person said, not what they had quoted.
    let said: String = match parse(body) {
        Content::Text(text) => text
            .lines()
            .filter(|l| !l.starts_with('>'))
            .collect::<Vec<_>>()
            .join(" "),
        _ => preview(body),
    };
    format!("> **{}**: {}\n\n", line(author, 64), line(&said, QUOTE_MAX))
}

/// The most characters of a message a quote keeps.
const QUOTE_MAX: usize = 160;

/// What starts a forwarded text: a quote line with an arrow and who wrote it, which reads well in
/// a client that does not know forwarded messages.
const FORWARD_START: &str = "> ↪ **";

/// `text` as sent on to another conversation, saying who wrote it. One that was already forwarded
/// keeps saying who wrote it first.
pub fn forwarded(author: &str, text: &str) -> String {
    if text.starts_with(FORWARD_START) {
        return text.to_owned();
    }
    let author: String = author
        .chars()
        .filter(|c| !matches!(c, '*' | '`' | '~' | '_' | '@' | '\n' | '\u{E000}'))
        .take(64)
        .collect();
    format!("{FORWARD_START}{}**\n\n{text}", author.trim())
}

/// A size for people: `840 B`, `12.4 KB`, `3.1 MB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    let label = UNITS.get(unit).copied().unwrap_or("TB");
    if value < 10.0 {
        format!("{value:.1} {label}")
    } else {
        format!("{value:.0} {label}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(name: &str) -> Attachment {
        Attachment {
            file: 7,
            name: name.into(),
            size: 1234,
            mime: "application/pdf".into(),
            key: "a2V5".into(),
            voice: None,
        }
    }

    #[test]
    fn a_file_message_round_trips_with_its_caption() {
        let a = attachment("Presupuesto 2027.pdf");
        assert_eq!(
            parse(&file_message(&a, "Para el lunes")),
            Content::File {
                attachment: a.clone(),
                caption: "Para el lunes"
            }
        );
        assert_eq!(
            parse(&file_message(&a, "")),
            Content::File {
                attachment: a,
                caption: ""
            }
        );
    }

    #[test]
    fn typed_text_and_broken_envelopes_stay_text() {
        assert_eq!(parse("agora-file:{}"), Content::Text("agora-file:{}"));
        let broken = format!("{FILE_PREFIX}{{not json");
        assert_eq!(parse(&broken), Content::Text(&broken));
    }

    #[test]
    fn names_from_a_message_cannot_point_elsewhere() {
        assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_file_name("C:\\Users\\x\\.bashrc"), "bashrc");
        assert_eq!(safe_file_name("..."), "file");
        assert_eq!(safe_file_name("a\u{0}b\nc.txt"), "abc.txt");
        assert_eq!(
            safe_file_name(&"x".repeat(1000)).chars().count(),
            FILE_NAME_MAX
        );
        let text = file_message(&attachment("/tmp/../informe.pdf"), "");
        let parsed = parse(&text);
        assert!(
            matches!(parsed, Content::File { attachment, .. } if attachment.name == "informe.pdf")
        );
    }

    #[test]
    fn history_keeps_the_newest_messages() {
        let messages: Vec<SharedMessage> = (0..150)
            .map(|i| SharedMessage {
                author: "Ana".into(),
                at: i,
                body: format!("m{i}"),
            })
            .collect();
        let Content::History(kept) = parse(&history_message(&messages)) else {
            panic!("not history");
        };
        assert_eq!(kept.len(), HISTORY_MAX);
        assert_eq!(kept.first().map(|m| m.at), Some(50));
    }

    #[test]
    fn a_history_share_always_fits_in_one_message() {
        let messages: Vec<SharedMessage> = (0..80)
            .map(|i| SharedMessage {
                author: "Ana".into(),
                at: i,
                body: "x".repeat(500),
            })
            .collect();
        let text = history_message(&messages);
        assert!(crate::validate::message_body(&text).is_ok());
        let Content::History(kept) = parse(&text) else {
            panic!("not history");
        };
        assert_eq!(kept.last().map(|m| m.at), Some(79));
        assert!(kept.len() < 80);
    }

    #[test]
    fn a_voice_message_round_trips_and_is_bounded() {
        let mut a = attachment("voice.wav");
        a.voice = Some(Voice {
            duration_ms: 7_400,
            waveform: vec![9; 40],
        });
        let text = file_message(&a, "");
        assert_eq!(preview(&text), "🎤 0:07");
        assert!(matches!(parse(&text), Content::File { attachment, .. } if attachment == a));
        a.voice = Some(Voice {
            duration_ms: u64::MAX,
            waveform: vec![9; 5_000],
        });
        let Content::File { attachment, .. } = parse(&file_message(&a, "")) else {
            panic!("not a file");
        };
        let voice = attachment.voice.unwrap();
        assert_eq!(voice.waveform.len(), WAVEFORM_MAX);
        assert_eq!(human_duration(voice.duration_ms), "24:00:00");
        // A file from a version without voice messages is still a file.
        assert!(!file_message(&attachment_without_voice(), "").contains("voice"));
    }

    fn attachment_without_voice() -> Attachment {
        attachment("a.pdf")
    }

    #[test]
    fn a_poll_round_trips_as_text_anyone_can_read() {
        let mut poll = Poll {
            question: "¿Dónde comemos?".into(),
            options: vec!["Casa Pepe".into(), " La  Plaza ".into(), "".into()],
            multiple: false,
        };
        let text = poll.text().unwrap();
        assert_eq!(text, "📊 **¿Dónde comemos?**\n① Casa Pepe\n② La Plaza");
        poll.options = vec!["Casa Pepe".into(), "La Plaza".into()];
        assert_eq!(parse(&text), Content::Poll(poll.clone()));
        assert_eq!(preview(&text), "📊 ¿Dónde comemos?");
        poll.multiple = true;
        assert_eq!(Poll::parse(&poll.text().unwrap()), Some(poll.clone()));
        poll.options.truncate(1);
        assert_eq!(poll.text(), None);
        for mark in POLL_MARKS {
            assert!(crate::validate::reaction(mark).is_ok());
        }
    }

    #[test]
    fn text_that_only_resembles_a_poll_stays_text() {
        for text in [
            "📊 **Ventas**",
            "📊 **Ventas**\n① una",
            "📊 **Ventas**\n② una\n① otra",
            "📊 **Ventas**\n① una\n② dos\ny ya",
            "📊 ****\n① una\n② dos",
        ] {
            assert_eq!(parse(text), Content::Text(text));
        }
    }

    #[test]
    fn a_quote_is_one_line_without_marks_or_mentions() {
        assert_eq!(
            quote("Ana", "> **Luis**: antes\n\nHola @marta,\n**mira**"),
            "> **Ana**: Hola marta, mira\n\n"
        );
        let long = quote("Ana", &"x".repeat(500));
        assert!(long.contains(&format!("{}…", "x".repeat(QUOTE_MAX))));
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(human_size(840), "840 B");
        assert_eq!(human_size(12_400), "12 KB");
        assert_eq!(human_size(3_100_000), "3.1 MB");
    }

    #[test]
    fn a_forwarded_text_names_its_author_once() {
        let once = forwarded("Ana *Ruiz*", "See you at ten");
        assert_eq!(once, "> ↪ **Ana Ruiz**\n\nSee you at ten");
        assert_eq!(forwarded("Luis", &once), once);
    }
}
