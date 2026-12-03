// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a conversation's scroll view remembers from one frame to the next, and the small rules
//! that keep it from jumping: stay on the newest message after sending, keep your place when
//! older messages are loaded above, and say how much arrived while you were reading further up.
//!
//! Everything here is plain arithmetic on ids and heights, so it is tested without a window.

use agora_core::MessageId;

/// How far above the end of the conversation the view must be before it counts as "reading
/// older messages" and the jump-to-latest button shows, in points.
pub const AWAY: f32 = 160.0;

/// What one conversation's view looked like the last time it was drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memo {
    /// Go to the newest message on the next frame: this person just sent something.
    pub to_latest: bool,
    /// The oldest loaded message, and how far below the top of the view it was drawn.
    pub first: Option<(MessageId, f32)>,
    /// The newest message there was the last time the view was at the end.
    pub bottom: Option<MessageId>,
    /// How far above the end of the conversation the view is.
    pub from_bottom: f32,
}

impl Memo {
    /// Is the person reading further up, far enough from the end that the newest message is out
    /// of sight?
    pub fn away(&self) -> bool {
        self.from_bottom > AWAY
    }
}

/// How far the view is from the end of its content, never negative and never not-a-number.
pub fn from_bottom(content_height: f32, view_height: f32, offset: f32) -> f32 {
    let gap = content_height - view_height - offset;
    if gap.is_finite() {
        gap.max(0.0)
    } else {
        0.0
    }
}

/// Did older messages just arrive above `before`, the message that used to be the first? A
/// message that was deleted, or a channel that was switched, is not that.
pub fn prepended(before: Option<MessageId>, ids: &[MessageId]) -> bool {
    match before {
        Some(id) => ids.first() != Some(&id) && ids.contains(&id),
        None => false,
    }
}

/// How many messages came in after `bottom`, the newest one seen from the end of the view.
pub fn unseen(bottom: Option<MessageId>, ids: &[MessageId]) -> usize {
    let Some(bottom) = bottom else {
        return 0;
    };
    match ids.iter().position(|id| *id == bottom) {
        Some(at) => ids.len() - at - 1,
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[i64]) -> Vec<MessageId> {
        list.iter().map(|n| MessageId(*n)).collect()
    }

    #[test]
    fn distance_from_the_end_is_never_negative() {
        assert_eq!(from_bottom(1000.0, 400.0, 600.0), 0.0);
        assert_eq!(from_bottom(1000.0, 400.0, 100.0), 500.0);
        // Rubber-banding past the end, or a view taller than its content.
        assert_eq!(from_bottom(1000.0, 400.0, 640.0), 0.0);
        assert_eq!(from_bottom(200.0, 400.0, 0.0), 0.0);
        assert_eq!(from_bottom(f32::NAN, 400.0, 0.0), 0.0);
        assert_eq!(from_bottom(f32::INFINITY, 400.0, 0.0), 0.0);
    }

    #[test]
    fn away_starts_past_the_threshold() {
        let near = Memo {
            from_bottom: AWAY,
            ..Memo::default()
        };
        let far = Memo {
            from_bottom: AWAY + 1.0,
            ..Memo::default()
        };
        assert!(!near.away());
        assert!(far.away());
    }

    #[test]
    fn older_messages_arriving_are_noticed() {
        let before = Some(MessageId(30));
        assert!(prepended(before, &ids(&[10, 20, 30, 40])));
        // Nothing changed.
        assert!(!prepended(before, &ids(&[30, 40])));
        // A new message at the end is not an older one above.
        assert!(!prepended(before, &ids(&[30, 40, 50])));
        // The first message was deleted: it is no longer there to keep in place.
        assert!(!prepended(before, &ids(&[40, 50])));
        // Nothing was remembered yet.
        assert!(!prepended(None, &ids(&[10, 20])));
        assert!(!prepended(before, &[]));
    }

    #[test]
    fn counts_what_came_in_while_reading_older_messages() {
        let all = ids(&[1, 2, 3, 4, 5]);
        assert_eq!(unseen(Some(MessageId(5)), &all), 0);
        assert_eq!(unseen(Some(MessageId(3)), &all), 2);
        assert_eq!(unseen(Some(MessageId(1)), &all), 4);
        // Nothing seen yet, or the message is gone: say nothing rather than guess.
        assert_eq!(unseen(None, &all), 0);
        assert_eq!(unseen(Some(MessageId(9)), &all), 0);
        assert_eq!(unseen(Some(MessageId(1)), &[]), 0);
    }
}
