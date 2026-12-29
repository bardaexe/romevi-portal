// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The orders on their way and the answers waited for, in this instance's memory only. An order is
//! handed to the part of the server that asks next, once; its answer goes to the one request
//! that waits for it. What nobody takes or waits for any more is dropped.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, oneshot};
use uuid::Uuid;

/// A part that did not ask for this long is gone: longer than its request is held, with room for a
/// slow line between two.
const GONE_AFTER: Duration = Duration::from_secs(40);
/// The most orders on their way to one server; one more is refused.
const MOST_WAITING: usize = 32;

/// What of a server holds a link.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// The running server.
    Server,
    /// The process beside it that starts it again.
    Keeper,
}

/// Who gives an order, as the server is told.
#[derive(Clone, Debug, Serialize)]
pub struct By {
    pub account: Uuid,
    pub name: String,
    pub owner: bool,
    pub rights: Vec<String>,
}

/// An order as the server takes it.
#[derive(Clone, Debug, Serialize)]
pub struct Order {
    pub id: Uuid,
    pub kind: String,
    pub args: Value,
    pub by: By,
}

/// What a part says of itself with every request.
#[derive(Clone, Debug, Deserialize)]
pub struct Told {
    pub part: Part,
    /// The form of its orders and answers.
    pub form: u32,
    pub instance_id: Uuid,
    /// The rights its owner lets the portal use.
    pub rights: Vec<String>,
    #[serde(default)]
    pub statistics: bool,
    #[serde(default)]
    pub state: Value,
}

/// An answer, or a refusal, as the server sent it.
#[derive(Debug, Deserialize)]
pub struct Answer {
    pub id: Uuid,
    pub ok: bool,
    #[serde(default)]
    pub result: Value,
    pub error: Option<Refusal>,
}

#[derive(Debug, Deserialize)]
pub struct Refusal {
    pub code: String,
    pub message: String,
}

/// One part's link.
struct Link {
    told: Told,
    seen: Instant,
    orders: VecDeque<Order>,
    bell: Arc<Notify>,
}

#[derive(Default)]
struct Server {
    links: HashMap<Part, Link>,
    /// The requests that wait for an answer, by the order's id.
    waiting: HashMap<Uuid, oneshot::Sender<Answer>>,
}

impl Server {
    fn live(&self, part: Part) -> Option<&Link> {
        let link = self.links.get(&part)?;
        (link.seen.elapsed() < GONE_AFTER).then_some(link)
    }
}

/// Why an order could not be handed over.
#[derive(Debug, PartialEq, Eq)]
pub enum NotSent {
    /// Neither part that could take it is there.
    Away,
    /// Too many are on their way.
    Busy,
}

/// Every server's links on this instance.
#[derive(Default)]
pub struct Relay(Mutex<HashMap<Uuid, Server>>);

impl Relay {
    fn held(&self) -> MutexGuard<'_, HashMap<Uuid, Server>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// `server`'s part said `told`: the bell its request waits for.
    pub fn listen(&self, server: Uuid, told: Told) -> Arc<Notify> {
        let mut held = self.held();
        let links = &mut held.entry(server).or_default().links;
        let part = told.part;
        let link = links.entry(part).or_insert_with(|| Link {
            told: told.clone(),
            seen: Instant::now(),
            orders: VecDeque::new(),
            bell: Arc::default(),
        });
        if link.told.instance_id != told.instance_id {
            // Another run: what was meant for the one before is not for it.
            link.orders.clear();
        }
        (link.told, link.seen) = (told, Instant::now());
        Arc::clone(&link.bell)
    }

    /// The orders waiting for that part, once.
    pub fn take(&self, server: Uuid, part: Part) -> Vec<Order> {
        let mut held = self.held();
        let Some(server) = held.get_mut(&server) else {
            return Vec::new();
        };
        let Some(link) = server.links.get_mut(&part) else {
            return Vec::new();
        };
        link.seen = Instant::now();
        let orders = std::mem::take(&mut link.orders);
        // One whose asker gave up is not carried out.
        orders
            .into_iter()
            .filter(|order| {
                let asker = server.waiting.get(&order.id);
                asker.is_some_and(|asker| !asker.is_closed())
            })
            .collect()
    }

    /// Hands `order` to `part` of `server`, or, with `else_other`, to the other part when that one
    /// is away. The answer comes through what is given back.
    pub fn send(
        &self,
        server: Uuid,
        (part, else_other): (Part, bool),
        order: Order,
    ) -> Result<oneshot::Receiver<Answer>, NotSent> {
        let mut held = self.held();
        let server = held.get_mut(&server).ok_or(NotSent::Away)?;
        let other = match part {
            Part::Server => Part::Keeper,
            Part::Keeper => Part::Server,
        };
        let taker = match (server.live(part), server.live(other)) {
            (Some(_), _) => part,
            (None, Some(_)) if else_other => other,
            _ => return Err(NotSent::Away),
        };
        server.waiting.retain(|_, asker| !asker.is_closed());
        if server.waiting.len() >= MOST_WAITING {
            return Err(NotSent::Busy);
        }
        let (answer, answered) = oneshot::channel();
        server.waiting.insert(order.id, answer);
        if let Some(link) = server.links.get_mut(&taker) {
            link.orders.push_back(order);
            link.bell.notify_one();
        }
        Ok(answered)
    }

    /// Gives `answer` to the request that waits for it, if it still does.
    pub fn answer(&self, server: Uuid, answer: Answer) {
        let asker = self
            .held()
            .get_mut(&server)
            .and_then(|server| server.waiting.remove(&answer.id));
        if let Some(asker) = asker {
            // The browser may have gone meanwhile.
            let _ = asker.send(answer);
        }
    }

    /// Drops the orders of `account` that wait for `server`: what it may do there changed.
    pub fn forget_person(&self, server: Uuid, account: Uuid) {
        let mut held = self.held();
        let Some(server) = held.get_mut(&server) else {
            return;
        };
        for link in server.links.values_mut() {
            link.orders.retain(|order| {
                let stays = order.by.account != account;
                if !stays {
                    // Whoever waits for it hears at once that nothing answers.
                    server.waiting.remove(&order.id);
                }
                stays
            });
        }
    }

    /// What `part` of `server` said last, while it is there.
    pub fn told(&self, server: Uuid, part: Part) -> Option<Told> {
        self.held()
            .get(&server)?
            .live(part)
            .map(|link| link.told.clone())
    }

    /// Forgets a server at once: it was deleted, or its key changed.
    pub fn forget(&self, server: Uuid) {
        self.held().remove(&server);
    }

    /// Forgets the servers that are gone, so memory tracks those that are there.
    pub fn shrink(&self) {
        self.held().retain(|_, server| {
            server
                .links
                .retain(|_, link| link.seen.elapsed() < GONE_AFTER);
            !server.links.is_empty()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn told(part: Part, run: Uuid) -> Told {
        Told {
            part,
            form: 1,
            instance_id: run,
            rights: vec!["view".into()],
            statistics: true,
            state: json!({}),
        }
    }

    fn order() -> Order {
        Order {
            id: Uuid::now_v7(),
            kind: "players.list".into(),
            args: json!({}),
            by: By {
                account: Uuid::nil(),
                name: "ana".into(),
                owner: true,
                rights: Vec::new(),
            },
        }
    }

    const EITHER: (Part, bool) = (Part::Server, true);

    #[test]
    fn an_order_goes_to_the_part_that_is_there_and_is_taken_once() {
        let (relay, server) = (Relay::default(), Uuid::now_v7());
        assert_eq!(
            relay.send(server, EITHER, order()).unwrap_err(),
            NotSent::Away
        );
        relay.listen(server, told(Part::Keeper, Uuid::nil()));
        let first = order();
        let mut answered = relay.send(server, EITHER, first.clone()).unwrap();
        assert!(relay.take(server, Part::Server).is_empty());
        assert_eq!(relay.take(server, Part::Keeper)[0].id, first.id);
        assert!(relay.take(server, Part::Keeper).is_empty());

        let answer = |id| Answer {
            id,
            ok: true,
            result: json!(5),
            error: None,
        };
        // Another server's answer reaches nobody.
        relay.answer(Uuid::now_v7(), answer(first.id));
        assert!(answered.try_recv().is_err());
        relay.answer(server, answer(first.id));
        assert_eq!(answered.try_recv().unwrap().result, json!(5));
    }

    #[test]
    fn an_order_for_the_keeper_alone_never_goes_to_the_server() {
        let (relay, server) = (Relay::default(), Uuid::now_v7());
        relay.listen(server, told(Part::Server, Uuid::nil()));
        let sent = relay.send(server, (Part::Keeper, false), order());
        assert_eq!(sent.unwrap_err(), NotSent::Away);
    }

    #[test]
    fn what_nobody_waits_for_is_not_carried_out() {
        let (relay, server) = (Relay::default(), Uuid::now_v7());
        relay.listen(server, told(Part::Server, Uuid::nil()));
        drop(relay.send(server, EITHER, order()).unwrap());
        assert!(relay.take(server, Part::Server).is_empty());
        // Nor what was meant for the run before.
        let _asker = relay.send(server, EITHER, order()).unwrap();
        relay.listen(server, told(Part::Server, Uuid::now_v7()));
        assert!(relay.take(server, Part::Server).is_empty());
    }

    #[test]
    fn the_orders_of_someone_who_was_removed_are_dropped() {
        let (relay, server) = (Relay::default(), Uuid::now_v7());
        relay.listen(server, told(Part::Server, Uuid::nil()));
        let mut theirs = order();
        theirs.by.account = Uuid::now_v7();
        let account = theirs.by.account;
        let mut gone = relay.send(server, EITHER, theirs).unwrap();
        let mine = order();
        let _asker = relay.send(server, EITHER, mine.clone()).unwrap();
        relay.forget_person(server, account);
        assert_eq!(
            gone.try_recv().unwrap_err(),
            oneshot::error::TryRecvError::Closed
        );
        let left = relay.take(server, Part::Server);
        assert_eq!((left.len(), left[0].id), (1, mine.id));
    }

    #[test]
    fn only_so_many_orders_wait() {
        let (relay, server) = (Relay::default(), Uuid::now_v7());
        relay.listen(server, told(Part::Server, Uuid::nil()));
        let askers: Vec<_> = (0..MOST_WAITING)
            .map(|_| relay.send(server, EITHER, order()).unwrap())
            .collect();
        assert_eq!(
            relay.send(server, EITHER, order()).unwrap_err(),
            NotSent::Busy
        );
        drop(askers);
        assert!(relay.send(server, EITHER, order()).is_ok());
    }
}
