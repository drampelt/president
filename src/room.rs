use crate::{game::*, net::*};
use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const BOT_NAMES: [&str; MAX_PLAYERS - 1] = ["Milo", "Iris", "Otto", "June", "Theo", "Luna", "Remy"];
const ADJECTIVES: &[&str] = &[
    "Bold", "Brave", "Calm", "Chill", "Cozy", "Dizzy", "Fancy", "Fast", "Fuzzy", "Happy", "Jolly",
    "Keen", "Lucky", "Merry", "Quick", "Quiet", "Royal", "Silly", "Snowy", "Sunny", "Swift",
    "Wild", "Witty", "Zippy",
];
const ANIMALS: &[&str] = &[
    "Badger", "Bear", "Bunny", "Crane", "Finch", "Fox", "Frog", "Gecko", "Hare", "Heron", "Koala",
    "Lynx", "Moose", "Otter", "Owl", "Panda", "Raven", "Robin", "Seal", "Shark", "Tiger", "Whale",
    "Wolf", "Yak",
];

fn random_name() -> String {
    let mut rng = rand::rng();
    let adjective = ADJECTIVES.choose(&mut rng).unwrap();
    let animal = ANIMALS.choose(&mut rng).unwrap();
    format!("{adjective} {animal}")
}

pub fn clean_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .take(12)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seat {
    pub name: String,
    pub bot: Option<Level>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Table {
    pub players: Vec<Seat>,
    pub rules: Rules,
    pub round: Option<Round>,
}
impl Default for Table {
    fn default() -> Self {
        let mut table = Self {
            players: vec![Seat {
                name: random_name(),
                bot: None,
            }],
            rules: Rules::default(),
            round: None,
        };
        table.resize(4);
        table
    }
}
impl Table {
    pub fn rename(&mut self, seat: usize, raw: &str) {
        let base = clean_name(raw);
        let base = base.as_str();
        let mut candidate = if base.is_empty() {
            format!("Guest {}", seat + 1)
        } else {
            base.to_owned()
        };
        let mut number = 2;
        while self
            .players
            .iter()
            .enumerate()
            .any(|(i, p)| i != seat && p.name.eq_ignore_ascii_case(&candidate))
        {
            let stem = if base.is_empty() { "Guest" } else { base };
            candidate = format!("{:.8} {number}", stem);
            number += 1;
        }
        self.players[seat].name = candidate;
    }
    pub fn resize(&mut self, n: usize) {
        self.players.resize_with(n, || Seat {
            name: String::new(),
            bot: Some(Level::Medium),
        });
        for (i, p) in self.players.iter_mut().enumerate() {
            if p.name.is_empty() {
                p.name = BOT_NAMES[i - 1].into();
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Message {
    Join(String),
    Move {
        round: u32,
        step: u32,
        cards: Vec<Card>,
    },
    View {
        table: Box<Table>,
        me: usize,
        hand: Vec<Card>,
    },
    Reject(String),
}

#[derive(Default)]
pub struct Room {
    pub table: Table,
    dealer: Dealer,
    pub me: usize,
    pub hand: Vec<Card>,
    pub net: Option<Network>,
    pub ticket: String,
    pub guest: bool,
    pub error: String,
    delay: f32,
    connecting: f32,
    links: HashMap<u64, Outbox>,
    peers: [Option<u64>; MAX_PLAYERS],
}

impl Room {
    pub fn online(&mut self, invite: Option<String>) {
        self.guest = invite.is_some();
        self.connecting = 0.;
        self.ticket.clear();
        self.error.clear();
        self.net = Some(Network::start(invite, false));
    }

    pub fn deal(&mut self) {
        let t = &mut self.table;
        t.round = Some(self.dealer.deal(t.players.len(), t.rules, t.round.as_ref()));
        self.delay = 1.75;
        self.sync();
    }

    fn view(&self, i: usize) -> Message {
        Message::View {
            table: Box::new(self.table.clone()),
            me: i,
            hand: self.dealer.hands.get(i).cloned().unwrap_or_default(),
        }
    }

    pub fn sync(&mut self) {
        if self.guest {
            return;
        }
        self.hand = self.dealer.hands.first().cloned().unwrap_or_default();
        for (i, id) in self.peers.iter().enumerate() {
            if let Some(tx) = id.and_then(|k| self.links.get(&k))
                && tx.try_send(self.view(i)).is_err()
            {
                tx.close();
            }
        }
    }

    fn play(&mut self, i: usize, cards: Vec<Card>) {
        let t = &mut self.table;
        let Some(r) = &mut t.round else { return };
        if self.guest {
            let msg = Message::Move {
                round: r.number,
                step: r.step,
                cards,
            };
            if let Some(tx) = self.links.get(&0) {
                let _ = tx.try_send(msg);
            }
        } else if self
            .dealer
            .act(r, t.rules, i, cards, &t.players[i].name)
            .is_ok()
        {
            self.delay = 1.25;
            self.sync();
        }
    }
    pub fn submit(&mut self, cards: Vec<Card>) {
        self.play(self.me, cards)
    }

    fn packet(&mut self, id: u64, msg: Message) {
        let Some(tx) = self.links.get(&id) else {
            return;
        };
        match msg {
            Message::Join(name) if !self.guest && !self.peers.contains(&Some(id)) => {
                let t = &mut self.table;
                if let Some(i) = t
                    .players
                    .iter()
                    .position(|p| p.bot.is_some())
                    .filter(|_| t.round.is_none())
                {
                    t.rename(i, &name);
                    t.players[i].bot = None;
                    self.peers[i] = Some(id);
                    self.sync();
                } else {
                    let _ = tx.try_send(Message::Reject("Table full or already playing".into()));
                    self.links.remove(&id);
                }
            }
            Message::Move { round, step, cards } if !self.guest => {
                if let Some(i) = self.peers.iter().position(|&p| p == Some(id))
                    && self
                        .table
                        .round
                        .as_ref()
                        .is_some_and(|r| r.number == round && r.step == step)
                {
                    self.play(i, cards)
                }
            }
            Message::View { table, me, hand } if self.guest => {
                let n = table.players.len();
                if !(2..=MAX_PLAYERS).contains(&n)
                    || me >= n
                    || hand.len() > 27
                    || hand.iter().any(|&c| c > JOKER)
                    || table.round.as_ref().is_some_and(|r| {
                        r.turn >= n
                            || r.owner >= n
                            || r.fallen.is_some_and(|i| {
                                i >= n
                                    || !table.rules.downfall
                                    || r.previous.len() != n
                                    || r.previous.first() != Some(&i)
                                    || r.counts[i] != 0
                            })
                            || r.tribute > 2
                            || (r.tribute > 0 && r.previous.len() != n)
                            || r.pile.len() > 53
                            || r.pile.iter().any(|play| !table.rules.valid_play(play))
                            || r.places.iter().chain(&r.previous).any(|&i| i >= n)
                            || r.counts.iter().any(|&v| v > 27)
                    })
                {
                    self.error = "Invalid room data".into();
                    return;
                }
                self.me = me;
                self.table = *table;
                self.hand = hand;
            }
            Message::Reject(s) if self.guest => self.error = s,
            _ => (),
        }
    }

    pub fn tick(&mut self, dt: f32) {
        for _ in 0..64 {
            let Some(e) = self.net.as_ref().and_then(|net| net.events.try_recv().ok()) else {
                break;
            };
            let before = self.table.round.as_ref().map(|r| (r.number, r.step));
            match e {
                Event::Ready(code) => self.ticket = code,
                Event::Connected(id, tx) => {
                    if self.guest {
                        let _ = tx.try_send(Message::Join(self.table.players[0].name.clone()));
                    }
                    self.links.insert(id, tx);
                }
                Event::Packet(id, m) => self.packet(id, m),
                Event::Left(id) => {
                    self.links.remove(&id);
                    if let Some(i) = self.peers.iter().position(|&p| p == Some(id)) {
                        self.peers[i] = None;
                        self.table.players[i] = Seat {
                            name: BOT_NAMES[i - 1].into(),
                            bot: Some(Level::Medium),
                        };
                        self.sync();
                    }
                }
                Event::Error(s) => {
                    if self.error.is_empty() {
                        self.error = if self.me > 0 {
                            "Host disconnected".into()
                        } else {
                            s
                        }
                    }
                }
            }
            // Present each accepted move once, even when several snapshots
            // arrive together after network lag.
            if self.table.round.as_ref().map(|r| (r.number, r.step)) != before {
                break;
            }
        }
        if self.net.is_some() && self.ticket.is_empty() && self.me == 0 && self.error.is_empty() {
            self.connecting += dt;
            if self.connecting > 30. {
                self.error = "Connection timed out. Try again.".into();
                self.net = None;
            }
        }
        if self.guest {
            return;
        }
        self.delay -= dt;
        if self.delay > 0. {
            return;
        }
        if let Some(r) = &self.table.round
            && !r.over()
        {
            let i = r.turn;
            if let Some(level) = self.table.players[i].bot {
                self.play(i, r.choose(self.table.rules, &self.dealer.hands[i], level));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_names_fit_even_when_sent_to_another_table() {
        for adjective in ADJECTIVES {
            for animal in ANIMALS {
                let name = format!("{adjective} {animal}");
                assert_eq!(clean_name(&name), name);
            }
        }
        let table = Table::default();
        let (adjective, animal) = table.players[0].name.split_once(' ').unwrap();
        assert!(ADJECTIVES.contains(&adjective) && ANIMALS.contains(&animal));
        assert_eq!(clean_name("  Jo! Sparrow  "), "Jo Sparrow");
        assert!(clean_name(" @ ").is_empty());
    }

    #[test]
    fn only_the_correct_guest_can_submit_a_move_once() {
        let mut host = Room::default();
        host.table.rename(0, "Alex");
        host.table.resize(MAX_PLAYERS);
        let mut inboxes = vec![];
        for i in 1..=MAX_PLAYERS as u64 {
            let (tx, rx) = async_channel::bounded(16);
            host.links.insert(i, tx);
            host.packet(i, Message::Join("Alex".into()));
            inboxes.push(rx);
        }
        assert!(matches!(
            inboxes[MAX_PLAYERS - 1].try_recv(),
            Ok(Message::Reject(_))
        ));
        assert_eq!(host.table.players[3].name, "Alex 4");
        host.table.rules.opening = false;
        host.deal();
        let lead = host.hand[0];
        // This fixes the next seat even if the first card is an eight.
        host.table.rules.eight = false;
        host.submit(vec![lead]);
        for i in 1..MAX_PLAYERS {
            let packet = std::iter::from_fn(|| inboxes[i - 1].try_recv().ok())
                .last()
                .unwrap();
            let Message::View { table, me, hand } = packet else {
                panic!("missing deal")
            };
            assert_eq!(me, i);
            assert_eq!(hand, host.dealer.hands[i]);
            assert_eq!(table.round.unwrap().counts, [6, 7, 7, 7, 7, 6, 6, 6]);
            assert!(hand.iter().all(|c| !host.hand.contains(c)));
        }
        let pass = |step| Message::Move {
            round: 1,
            step,
            cards: vec![],
        };
        host.packet(2, pass(1));
        host.packet(1, pass(0));
        assert_eq!(host.table.round.as_ref().unwrap().step, 1);
        host.packet(1, pass(1));
        host.packet(1, pass(1));
        assert_eq!(host.table.round.as_ref().unwrap().step, 2);
    }

    #[test]
    fn long_runs_round_trip_between_guest_and_host() {
        let mut host = Room::default();
        let (tx, rx) = async_channel::bounded(4);
        host.links.insert(9, tx);
        host.packet(9, Message::Join("Guest".into()));
        host.table.rules.eight = false;
        host.dealer.hands = vec![
            vec![0, 4, 8, 12, 16, 48],
            vec![5, 9, 13, 17, 21, 49],
            vec![2],
            vec![3],
        ];
        host.table.round = Some(Round {
            number: 1,
            counts: [6, 6, 1, 1, 0, 0, 0, 0],
            ..Default::default()
        });
        let mut guest = Room {
            guest: true,
            ..Default::default()
        };
        let (tx, commands) = async_channel::bounded(1);
        guest.links.insert(0, tx);
        let sync = |guest: &mut Room| {
            let view = std::iter::from_fn(|| rx.try_recv().ok()).last().unwrap();
            let bytes = serde_json::to_vec(&view).unwrap();
            guest.packet(0, serde_json::from_slice(&bytes).unwrap());
            assert!(guest.error.is_empty());
        };
        host.submit(vec![0, 4, 8, 12, 16]);
        sync(&mut guest);
        assert!(guest.table.rules.runs);
        assert_eq!(guest.table.round.as_ref().unwrap().top(), [0, 4, 8, 12, 16]);
        guest.submit(vec![5, 9, 13, 17, 21]);
        host.packet(9, commands.try_recv().unwrap());
        sync(&mut guest);
        assert_eq!(guest.hand, [49]);
        let r = guest.table.round.as_ref().unwrap();
        assert_eq!(r.pile.len(), 2);
        assert_eq!(r.top(), [5, 9, 13, 17, 21]);
        assert_eq!(r.turn, 2);
    }

    #[test]
    fn guest_loses_hand_and_sees_reserved_rank_on_downfall() {
        let mut host = Room::default();
        host.table.rules.downfall = true;
        host.dealer.hands = vec![vec![0], vec![4, 5], vec![8], vec![12]];
        host.table.round = Some(Round {
            number: 2,
            previous: vec![1, 2, 3, 0],
            counts: [1, 2, 1, 1, 0, 0, 0, 0],
            ..Default::default()
        });
        let mut guest = Room {
            guest: true,
            ..Default::default()
        };
        let (tx, _rx) = async_channel::bounded(2);
        guest.links.insert(0, tx);
        let sync = |guest: &mut Room, host: &Room| {
            let bytes = serde_json::to_vec(&host.view(1)).unwrap();
            guest.packet(0, serde_json::from_slice(&bytes).unwrap());
            assert!(guest.error.is_empty());
        };
        sync(&mut guest, &host);
        assert_eq!(guest.hand, [4, 5]);
        host.submit(vec![0]);
        sync(&mut guest, &host);
        let r = guest.table.round.as_ref().unwrap();
        assert!(guest.hand.is_empty() && guest.table.rules.downfall);
        assert_eq!((r.place(guest.me), r.turn), (Some(3), 2));
    }

    #[test]
    fn remote_tribute_is_private_and_cannot_be_replayed() {
        let mut host = Room::default();
        let (tx, rx) = async_channel::bounded(12);
        host.links.insert(9, tx);
        host.packet(9, Message::Join("Guest".into()));
        host.table.round = Some(Round {
            number: 1,
            places: vec![1, 0, 2, 3],
            ..Default::default()
        });
        host.deal();
        let given = host.dealer.hands[1][..2].to_vec();
        let before = host.dealer.hands[3].clone();
        let submit = || Message::Move {
            round: 2,
            step: 0,
            cards: given.clone(),
        };
        host.packet(9, submit());
        host.packet(9, submit());
        let view = std::iter::from_fn(|| rx.try_recv().ok()).last().unwrap();
        let Message::View { table, me, hand } = view else {
            panic!("missing tribute view")
        };
        let r = table.round.unwrap();
        assert_eq!(me, 1);
        assert_eq!((r.step, r.turn, r.tribute), (1, 0, 1));
        assert!(r.pile.is_empty() && r.note.is_empty());
        assert!(before.iter().rev().take(2).all(|c| hand.contains(c)));
        assert!(given.iter().all(|c| host.dealer.hands[3].contains(c)));
        assert_eq!(host.hand, host.dealer.hands[0]);
        host.submit(vec![host.hand[3]]);
        let r = host.table.round.as_ref().unwrap();
        assert_eq!((r.step, r.turn, r.tribute), (2, 3, 0));
    }

    #[test]
    #[ignore = "contacts public relays"]
    fn relay_table() {
        let mut host = Room {
            net: Some(Network::start(None, true)),
            ..Default::default()
        };
        host.table.resize(MAX_PLAYERS);
        let mut guests = Vec::new();
        let start = std::time::Instant::now();
        let mut sent = false;
        let mut disconnected = None;
        loop {
            host.tick(0.);
            assert!(
                start.elapsed().as_secs() < 45,
                "Relay timeout with {} guests",
                guests.len()
            );
            assert!(host.error.is_empty(), "{}", host.error);
            if !host.ticket.is_empty() && guests.is_empty() {
                for _ in 1..MAX_PLAYERS {
                    guests.push(Room {
                        guest: true,
                        net: Some(Network::start(Some(host.ticket.clone()), true)),
                        ..Default::default()
                    });
                }
            }
            for g in &mut guests {
                g.tick(0.);
                assert!(g.error.is_empty(), "{}", g.error);
            }
            if guests.len() == MAX_PLAYERS - 1
                && guests.iter().all(|g| g.me > 0)
                && host.table.round.is_none()
            {
                host.table.rules.opening = false;
                host.table.rules.eight = false;
                host.deal();
                host.submit(vec![host.hand[0]]);
            }
            if !sent
                && guests.len() == MAX_PLAYERS - 1
                && guests
                    .iter()
                    .all(|g| g.table.round.as_ref().is_some_and(|r| r.step == 1))
            {
                for g in &guests {
                    assert_eq!(g.hand, host.dealer.hands[g.me]);
                }
                guests
                    .iter_mut()
                    .find(|g| g.me == 1)
                    .unwrap()
                    .submit(vec![]);
                sent = true;
            }
            if sent
                && disconnected.is_none()
                && guests
                    .iter()
                    .all(|g| g.table.round.as_ref().unwrap().step == 2)
            {
                let idx = guests.iter().position(|g| g.me == 2).unwrap();
                disconnected = Some(guests.remove(idx).me);
            }
            if let Some(i) = disconnected
                && host.table.players[i].bot.is_some()
            {
                host.tick(2.);
                assert_eq!(host.table.round.as_ref().unwrap().step, 3);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
}
