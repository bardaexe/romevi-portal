// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What happens in conversations, told to the launchers as it happens.
//!
//! A browser hears of a new message from Stream. The launcher and the overlay in the game carry no
//! Stream client: they keep one answer of the portal's open (`GET /launcher/chat/events`,
//! server-sent events). Everything in a conversation is made by this API, so it knows what happens
//! without asking Stream: each handler tells the people it concerns ([`tell`]).
//!
//! Every instance hears it through PostgreSQL's notifications ([`subscription`]) and hands it to the
//! open answers of those people alone. The latest events stay in memory, never in the database
//! (Stream alone keeps what people wrote), so that a launcher whose answer ended after its time
//! ([`OPEN_FOR`]) goes on where it was. One that was away longer, or reaches another instance, is
//! told it may have missed something and reads its conversations again.
//!
//! Open answers cost a connection each, so they are counted: [`PER_PERSON`] and [`IN_ALL`].

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use futures::FutureExt;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use uuid::Uuid;

use super::model::Line;
use super::store;
use crate::platform::notices::{Notice, Subscription};
use crate::state::AppState;

/// The channel events are announced on.
const CHANNEL: &str = "romevi_chat";
/// The most bytes one announcement takes (PostgreSQL's limit is under 8000).
const ANNOUNCEMENT_MAX: usize = 7900;
/// Events an instance remembers, for launchers whose answer ended and who come back.
const KEPT: usize = 2000;
/// Answers open for one person at once: their window, their overlay, a second PC.
const PER_PERSON: usize = 4;
/// Answers open on one instance at once.
const IN_ALL: usize = 5000;
/// Events waiting for one connection to take them; one that lags further behind is ended, and
/// comes back to read again.
const WAITING_MAX: usize = 64;

/// One thing that happened, in the names Stream gives the browsers' events.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    /// The conversation it happened in; none for a support ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Uuid>,
    /// `message.new`: the message. Left out when it is too long to announce: the launcher reads
    /// the conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<Line>,
}

impl Event {
    /// `kind` in the conversation `channel`.
    pub fn of(kind: &str, channel: Uuid) -> Self {
        Self {
            kind: kind.to_owned(),
            channel_id: Some(channel),
            message: None,
        }
    }

    pub fn message(channel: Uuid, message: Line) -> Self {
        Self {
            message: Some(message),
            ..Self::of("message.new", channel)
        }
    }

    pub fn ticket() -> Self {
        Self {
            kind: "ticket_updated".to_owned(),
            channel_id: None,
            message: None,
        }
    }
}

/// An event and whom it concerns.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Told {
    people: Vec<Uuid>,
    event: Event,
}

/// What a launcher is sent: what happened, and the place to go on from after it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct News {
    pub after: String,
    pub events: Vec<Event>,
    /// Something may have happened that is not here: read the conversations again.
    pub missed: bool,
}

/// Why no answer is opened.
#[derive(Debug, PartialEq, Eq)]
pub enum Full {
    Person,
    Instance,
}

struct Listener {
    number: u64,
    news: mpsc::Sender<News>,
}

struct Heard {
    /// Named anew whenever something may have been missed: a place in another run is no place here.
    run: Uuid,
    /// The number of the last event.
    last: u64,
    events: VecDeque<(u64, Told)>,
    listeners: HashMap<Uuid, Vec<Listener>>,
    /// Open answers in all, and the number of the next.
    open: usize,
    next: u64,
}

/// What this instance heard lately, and who listens to it.
pub struct Live(Arc<Mutex<Heard>>);

impl Default for Live {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Heard {
            run: Uuid::now_v7(),
            last: 0,
            events: VecDeque::new(),
            listeners: HashMap::new(),
            open: 0,
            next: 0,
        })))
    }
}

fn lock(heard: &Mutex<Heard>) -> MutexGuard<'_, Heard> {
    heard
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Heard {
    fn place(&self) -> String {
        format!("{}.{}", self.run, self.last)
    }

    /// What concerns `person` after the place `after`. Without one there is nothing to miss: the
    /// launcher starts here, and reads its conversations next.
    fn since(&self, person: Uuid, after: Option<&str>) -> News {
        let known = after.and_then(|after| {
            let (run, number) = after.split_once('.')?;
            let number: u64 = number.parse().ok()?;
            let here = run.parse() == Ok(self.run) && number <= self.last;
            // The event right after the place is still kept.
            let kept = here && self.last - number <= self.events.len() as u64;
            kept.then_some(number)
        });
        let events = known.map_or_else(Vec::new, |number| {
            self.events
                .iter()
                .filter(|(at, told)| *at > number && told.people.contains(&person))
                .map(|(_, told)| told.event.clone())
                .collect()
        });
        News {
            after: self.place(),
            events,
            missed: after.is_some() && known.is_none(),
        }
    }

    /// Sends `news` to the listeners of `person`, ending those that do not keep up.
    fn send(&mut self, person: Uuid, news: &News) {
        let Some(listeners) = self.listeners.get_mut(&person) else {
            return;
        };
        let before = listeners.len();
        listeners.retain(|listener| listener.news.try_send(news.clone()).is_ok());
        self.open -= before - listeners.len();
        if listeners.is_empty() {
            self.listeners.remove(&person);
        }
    }
}

/// One open answer's end of it: it is counted until this is dropped.
pub struct Listening {
    person: Uuid,
    number: u64,
    pub news: mpsc::Receiver<News>,
    heard: Arc<Mutex<Heard>>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        let mut heard = lock(&self.heard);
        let Some(listeners) = heard.listeners.get_mut(&self.person) else {
            return;
        };
        let before = listeners.len();
        listeners.retain(|listener| listener.number != self.number);
        let (gone, empty) = (before - listeners.len(), listeners.is_empty());
        if empty {
            heard.listeners.remove(&self.person);
        }
        heard.open -= gone;
    }
}

impl Live {
    /// Opens an answer for `person`: what they missed since `after` first, then what comes.
    pub fn listen(&self, person: Uuid, after: Option<&str>) -> Result<(News, Listening), Full> {
        let mut heard = lock(&self.0);
        if heard.open >= IN_ALL {
            return Err(Full::Instance);
        }
        let first = heard.since(person, after);
        heard.next += 1;
        let number = heard.next;
        let listeners = heard.listeners.entry(person).or_default();
        if listeners.len() >= PER_PERSON {
            return Err(Full::Person);
        }
        let (sender, news) = mpsc::channel(WAITING_MAX);
        listeners.push(Listener {
            number,
            news: sender,
        });
        heard.open += 1;
        drop(heard);
        let listening = Listening {
            person,
            number,
            news,
            heard: Arc::clone(&self.0),
        };
        Ok((first, listening))
    }

    fn keep(&self, told: Told) {
        let mut heard = lock(&self.0);
        heard.last += 1;
        let number = heard.last;
        let news = News {
            after: heard.place(),
            events: vec![told.event.clone()],
            missed: false,
        };
        for person in &told.people {
            heard.send(*person, &news);
        }
        heard.events.push_back((number, told));
        if heard.events.len() > KEPT {
            heard.events.pop_front();
        }
    }

    /// The notifications arrive again: what was announced meanwhile was missed, by everyone.
    fn start_over(&self) {
        let mut heard = lock(&self.0);
        heard.run = Uuid::now_v7();
        heard.events.clear();
        let news = News {
            after: heard.place(),
            events: Vec::new(),
            missed: true,
        };
        let people: Vec<Uuid> = heard.listeners.keys().copied().collect();
        for person in people {
            heard.send(person, &news);
        }
    }
}

/// Every instance's ear.
pub fn subscription(state: AppState) -> Subscription {
    Subscription {
        channel: CHANNEL,
        handler: Arc::new(move |notice| {
            match notice {
                Notice::Received(payload) => match serde_json::from_str(&payload) {
                    Ok(told) => state.chat_live.keep(told),
                    Err(error) => tracing::warn!(%error, "a chat announcement not understood"),
                },
                Notice::Connected => state.chat_live.start_over(),
            }
            futures::future::ready(Ok(())).boxed()
        }),
    }
}

/// The announcement's text; a message too long for one goes without its words.
fn announcement(people: Vec<Uuid>, event: Event) -> serde_json::Result<String> {
    let mut told = Told { people, event };
    let text = serde_json::to_string(&told)?;
    if text.len() <= ANNOUNCEMENT_MAX {
        return Ok(text);
    }
    told.event.message = None;
    serde_json::to_string(&told)
}

/// Tells `people` of `event`, on every instance. A failure is logged: what happened is done, and
/// a launcher sees it when it next reads.
pub async fn tell(state: &AppState, people: Vec<Uuid>, event: Event) {
    if people.is_empty() {
        return;
    }
    let sent = async {
        let text = announcement(people, event)?;
        store::announce(&state.db, CHANNEL, &text).await?;
        anyhow::Ok(())
    }
    .await;
    if let Err(error) = sent {
        tracing::warn!(error = ?error, "could not announce a chat event");
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::Speaker;
    use super::*;

    fn told(people: &[Uuid], kind: &str) -> Told {
        Told {
            people: people.to_vec(),
            event: Event::of(kind, Uuid::nil()),
        }
    }

    fn kinds(news: &News) -> Vec<&str> {
        news.events
            .iter()
            .map(|event| event.kind.as_str())
            .collect()
    }

    fn open(live: &Live) -> usize {
        lock(&live.0).open
    }

    #[test]
    fn an_open_answer_hears_what_concerns_its_player_alone() {
        let live = Live::default();
        let (ana, ben) = (Uuid::now_v7(), Uuid::now_v7());
        let (first, mut listening) = live.listen(ana, None).unwrap();
        assert!(first.events.is_empty() && !first.missed);
        live.keep(told(&[ben], "member.removed"));
        live.keep(told(&[ana, ben], "message.new"));
        let news = listening.news.try_recv().unwrap();
        assert_eq!(kinds(&news), ["message.new"]);
        assert!(listening.news.try_recv().is_err());
        // The next answer goes on where this one was, and nothing is read again.
        drop(listening);
        live.keep(told(&[ana], "channel.updated"));
        let (next, _listening) = live.listen(ana, Some(&news.after)).unwrap();
        assert_eq!(kinds(&next), ["channel.updated"]);
        assert!(!next.missed);
    }

    #[test]
    fn a_launcher_that_may_have_missed_something_is_told_so() {
        let live = Live::default();
        let ana = Uuid::now_v7();
        let since = |after: &str| lock(&live.0).since(ana, Some(after));
        let start = lock(&live.0).place();
        for _ in 0..KEPT {
            live.keep(told(&[ana], "message.new"));
        }
        assert!(!since(&start).missed, "all still here");
        live.keep(told(&[ana], "message.new"));
        assert!(since(&start).missed && since(&start).events.is_empty());
        // The notifications were away: everyone who listens hears it, and old places are none.
        let place = lock(&live.0).place();
        let (_, mut listening) = live.listen(ana, None).unwrap();
        live.start_over();
        let news = listening.news.try_recv().unwrap();
        assert!(news.missed && !since(&news.after).missed);
        let elsewhere = format!("{}.0", Uuid::now_v7());
        for other in [place.as_str(), elsewhere.as_str(), "x", ""] {
            assert!(since(other).missed, "{other}");
        }
    }

    #[test]
    fn open_answers_are_counted_and_given_back() {
        let live = Live::default();
        let ana = Uuid::now_v7();
        let mut hers: Vec<_> = (0..PER_PERSON)
            .map(|_| live.listen(ana, None).unwrap().1)
            .collect();
        assert_eq!(live.listen(ana, None).err(), Some(Full::Person));
        hers.pop();
        hers.push(live.listen(ana, None).unwrap().1);
        let others: Vec<_> = (PER_PERSON..IN_ALL)
            .map(|_| live.listen(Uuid::now_v7(), None).unwrap().1)
            .collect();
        assert_eq!(
            live.listen(Uuid::now_v7(), None).err(),
            Some(Full::Instance)
        );
        drop(others);
        drop(hers);
        assert_eq!(open(&live), 0);
        assert!(lock(&live.0).listeners.is_empty());
    }

    #[test]
    fn a_connection_that_takes_nothing_is_ended_and_counted_once() {
        let live = Live::default();
        let ana = Uuid::now_v7();
        let (_, mut listening) = live.listen(ana, None).unwrap();
        for _ in 0..=WAITING_MAX {
            live.keep(told(&[ana], "message.new"));
        }
        assert_eq!(open(&live), 0);
        for _ in 0..WAITING_MAX {
            assert!(listening.news.try_recv().is_ok());
        }
        let ended = listening.news.try_recv();
        assert_eq!(ended, Err(mpsc::error::TryRecvError::Disconnected));
        drop(listening);
        assert_eq!(open(&live), 0);
    }

    #[test]
    fn a_message_too_long_to_announce_goes_without_its_words() {
        let line = |text: String| Line {
            id: "m1".into(),
            text,
            user: Speaker {
                id: "u1".into(),
                name: "Ana".into(),
                image: None,
            },
            created_at: "2026-12-17T09:00:00Z".into(),
        };
        let sent = |text: String| {
            let event = Event::message(Uuid::nil(), line(text));
            let text = announcement(vec![Uuid::nil(); 25], event).unwrap();
            assert!(text.len() <= ANNOUNCEMENT_MAX);
            serde_json::from_str::<Told>(&text).unwrap().event
        };
        assert_eq!(sent("hi".into()).message.unwrap().text, "hi");
        let long = sent("\u{1f697}".repeat(2000));
        assert_eq!(long.kind, "message.new");
        assert!(long.message.is_none());
    }
}
