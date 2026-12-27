use rand::{Rng, seq::SliceRandom};
use serde::{Deserialize, Serialize};

// Sorted by strength, then diamonds, clubs, hearts, spades.
pub const MAX_PLAYERS: usize = 8;
pub type Card = u8;
pub const JOKER: Card = 52;
const MAX_RUN: usize = JOKER as usize / 4;
pub const RANKS: [&str; 14] = [
    "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2", "Joker",
];
pub fn label(c: Card) -> String {
    if c == JOKER {
        return "Joker".into();
    }
    format!(
        "{}{}",
        RANKS[c as usize / 4],
        ["♦", "♣", "♥", "♠"][c as usize % 4]
    )
}

// Hands, submitted plays and pile entries are sorted by card ID. Advancing
// four IDs moves up one rank without changing suit, from 3 through 2.
pub fn is_run(cards: &[Card]) -> bool {
    (3..=MAX_RUN).contains(&cards.len())
        && cards.iter().all(|&c| c < JOKER)
        && cards.windows(2).all(|w| w[1] == w[0] + 4)
}

pub fn play_label(cards: &[Card]) -> String {
    if is_run(cards) {
        format!(
            "{}-card run  {}–{}",
            cards.len(),
            label(cards[0]),
            label(cards[cards.len() - 1])
        )
    } else {
        cards
            .iter()
            .map(|&c| label(c))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub revolution: bool,
    pub eight: bool,
    pub joker: bool,
    pub counter: bool,
    pub jack: bool,
    pub exchange: bool,
    pub opening: bool,
    #[serde(default)]
    pub downfall: bool,
    #[serde(default)]
    pub runs: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            revolution: true,
            eight: true,
            joker: true,
            counter: true,
            jack: false,
            exchange: true,
            opening: true,
            downfall: false,
            runs: true,
        }
    }
}

impl Rules {
    pub fn valid_play(self, cards: &[Card]) -> bool {
        let set = (1..=4).contains(&cards.len())
            && cards[cards.len() - 1] <= JOKER
            && cards
                .windows(2)
                .all(|w| w[0] < w[1] && w[0] / 4 == w[1] / 4);
        set || (self.runs && is_run(cards))
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Round {
    pub number: u32,
    pub turn: usize,
    // Keep the final cut on screen briefly, while the next lead is already legal.
    pub pile: Vec<Vec<Card>>,
    pub cleared: bool,
    // Number of cards still owed by the current chooser, or zero during play.
    pub tribute: usize,
    pub owner: usize,
    pub passed: [bool; MAX_PLAYERS],
    // Finishers in order. Reserve the last place until all other ranks are known.
    pub places: Vec<usize>,
    #[serde(default)]
    pub fallen: Option<usize>,
    pub previous: Vec<usize>,
    pub counts: [usize; MAX_PLAYERS],
    pub revolution: bool,
    pub jack: bool,
    pub opening: bool,
    pub note: String,
    pub step: u32,
}

pub fn title(place: usize, n: usize) -> &'static str {
    match place {
        0 => "President",
        1 if n >= 4 => "Vice President",
        i if i + 1 == n => "Scum",
        i if n >= 4 && i + 2 == n => "Vice Scum",
        _ => "Citizen",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Revolution,
    JackBack,
    EightClear,
    SpadeReversal,
}

impl Round {
    // Read the actual play, including a cut or winning set, before top() hides it.
    // A pass leaves the same pile visible, so only call this on a new play.
    pub fn specials(&self, rules: Rules) -> impl Iterator<Item = Special> + use<> {
        let mut plays = self.pile.iter().rev();
        let cards = plays.next().map(Vec::as_slice).unwrap_or_default();
        let revolution = rules.revolution && cards.len() == 4 && !is_run(cards);
        let jack = rules.jack && cards.iter().any(|&c| c / 4 == 8);
        let eight = rules.eight && cards.iter().any(|&c| c / 4 == 5);
        let counter = rules.counter && cards == [3] && plays.next().is_some_and(|p| p == &[JOKER]);
        [
            revolution.then_some(Special::Revolution),
            jack.then_some(Special::JackBack),
            eight.then_some(Special::EightClear),
            counter.then_some(Special::SpadeReversal),
        ]
        .into_iter()
        .flatten()
    }

    pub fn tribute_partner(&self) -> usize {
        let from_bottom = if self.tribute == 2 { 1 } else { 2 };
        self.previous[self.previous.len() - from_bottom]
    }

    pub fn top(&self) -> &[Card] {
        if self.cleared {
            return &[];
        }
        self.pile.last().map(Vec::as_slice).unwrap_or_default()
    }

    pub fn over(&self) -> bool {
        // In heads-up Downfall both hands leave play on the same move.
        !self.places.is_empty() && self.counts.iter().filter(|&&x| x > 0).count() <= 1
    }

    pub fn finishers(&self) -> &[usize] {
        let count = self
            .places
            .iter()
            .take_while(|&&i| self.counts[i] == 0 && self.fallen != Some(i))
            .count();
        &self.places[..count]
    }

    pub fn place(&self, seat: usize) -> Option<usize> {
        if self.fallen == Some(seat) {
            self.previous.len().checked_sub(1)
        } else {
            self.places.iter().position(|&i| i == seat)
        }
    }

    // Stop showing a prior title once another player has secured that rank.
    pub fn defending_place(&self, seat: usize) -> Option<usize> {
        let rank = self.previous.iter().position(|&i| i == seat)?;
        let taken =
            rank < self.places.len() || (self.fallen.is_some() && rank + 1 == self.previous.len());
        (!taken).then_some(rank)
    }

    pub fn reversed(&self) -> bool {
        self.revolution ^ self.jack
    }

    pub fn check(&self, rules: Rules, cards: &[Card]) -> Result<(), &'static str> {
        if self.tribute > 0 {
            return if cards.len() == self.tribute {
                Ok(())
            } else {
                Err("Choose the required tribute")
            };
        }
        if cards.is_empty() {
            return if self.top().is_empty() {
                Err("Choose cards to lead")
            } else {
                Ok(())
            };
        }
        let rank = cards[0] / 4;
        if !rules.valid_play(cards) {
            return Err(if rules.runs {
                "Runs need 3+ in sequence, one suit"
            } else {
                "Choose cards of one rank"
            });
        }
        if self.opening && !cards.contains(&0) {
            return Err("Include the 3♦ to open");
        }
        if self.top().is_empty() {
            return Ok(());
        }
        if cards.len() != self.top().len() {
            return Err("Match the number of cards");
        }
        let run = is_run(cards);
        if run != is_run(self.top()) {
            return Err(if !run {
                "Match the run with another run"
            } else {
                "Match the set with one rank"
            });
        }
        if self.top()[0] == JOKER {
            return if rules.counter && cards == [3] {
                Ok(())
            } else {
                Err(if rules.counter {
                    "Only 3♠ can reverse a Joker"
                } else {
                    "Pass against a Joker"
                })
            };
        }
        if cards[0] == JOKER {
            return Ok(());
        }
        let old = self.top()[0] / 4;
        if self.reversed() {
            if rank >= old {
                return Err(if run {
                    "Start the run lower"
                } else {
                    "Play a lower rank"
                });
            }
        } else if rank <= old {
            return Err(if run {
                "Start the run higher"
            } else {
                "Play a higher rank"
            });
        }
        Ok(())
    }

    pub fn moves(&self, rules: Rules, hand: &[Card]) -> Vec<Vec<Card>> {
        let mut out = Vec::new();
        for group in hand.chunk_by(|a, b| a / 4 == b / 4) {
            for n in 1..=group.len() {
                let set = &group[..n];
                if self.check(rules, set).is_ok() {
                    out.push(set.to_vec());
                }
            }
            if group.contains(&3) && group[0] != 3 && self.top() == [JOKER] && rules.counter {
                out.push(vec![3]);
            }
        }
        if rules.runs && self.tribute == 0 && (self.top().is_empty() || is_run(self.top())) {
            // Every starting card and every prefix are distinct legal candidates.
            let mut run = Vec::with_capacity(MAX_RUN);
            for &start in hand {
                run.clear();
                for card in (start..JOKER).step_by(4) {
                    if hand.binary_search(&card).is_err() {
                        break;
                    }
                    run.push(card);
                    if run.len() >= 3 && self.check(rules, &run).is_ok() {
                        out.push(run.clone());
                    }
                }
            }
        }
        out
    }

    pub fn choose(&self, rules: Rules, hand: &[Card], level: Level) -> Vec<Card> {
        if self.tribute > 0 {
            return hand.iter().take(self.tribute).copied().collect();
        }
        let moves = self.moves(rules, hand);
        if moves.is_empty() {
            return Vec::new();
        }
        if level == Level::Easy {
            return moves[rand::rng().random_range(0..moves.len())].clone();
        }
        let urgent = self
            .counts
            .iter()
            .enumerate()
            .any(|(i, &n)| i != self.turn && n == 1 && !self.passed[i]);
        moves
            .into_iter()
            .min_by_key(|cards| {
                let rank = (cards[0] / 4) as i32;
                let cost = if self.reversed() && rank != 13 {
                    12 - rank
                } else {
                    rank
                };
                if cards.len() == hand.len() {
                    return -1000;
                }
                if level == Level::Medium {
                    return cost * 5 - cards.len() as i32;
                }
                // A run can break up a set at any rank along its length.
                let split = hand
                    .iter()
                    .any(|c| !cards.contains(c) && cards.iter().any(|played| played / 4 == c / 4));
                let keep_lead = rules.eight && cards.iter().any(|&c| c / 4 == 5);
                let strength = if urgent && !self.top().is_empty() {
                    -cost
                } else {
                    cost
                };
                strength + 7 * split as i32 - 4 * cards.len() as i32 - 6 * keep_lead as i32
            })
            .unwrap()
    }
}

#[derive(Default)]
pub struct Dealer {
    pub hands: Vec<Vec<Card>>,
}

impl Dealer {
    pub fn deal(&mut self, n: usize, rules: Rules, last: Option<&Round>) -> Round {
        let mut deck: Vec<_> = (0..52 + rules.joker as u8).collect();
        deck.shuffle(&mut rand::rng());
        self.hands = vec![Vec::new(); n];
        for (i, c) in deck.into_iter().enumerate() {
            self.hands[i % n].push(c);
        }
        for h in &mut self.hands {
            h.sort_unstable();
        }
        let mut r = Round {
            number: 1,
            opening: rules.opening,
            ..Default::default()
        };
        if let Some(last) = last {
            r.number = last.number + 1;
            r.previous = last.places.clone();
            r.opening = false;
            r.turn = last.places[n - 1];
            if rules.exchange {
                r.tribute = 2;
                r.turn = r.previous[0];
            }
        } else if rules.opening {
            r.turn = self.hands.iter().position(|h| h.contains(&0)).unwrap();
            r.note = "3♦ opens the round".into();
        }
        for (i, h) in self.hands.iter().enumerate() {
            r.counts[i] = h.len();
        }
        r
    }

    pub fn act(
        &mut self,
        r: &mut Round,
        rules: Rules,
        seat: usize,
        mut cards: Vec<Card>,
        name: &str,
    ) -> Result<(), &'static str> {
        let n = self.hands.len();
        if seat != r.turn || seat >= n || r.places.len() == n {
            return Err("Wait for your turn");
        }
        if cards.len() > MAX_RUN {
            return Err("Too many cards");
        }
        cards.sort_unstable();
        let hand = &mut self.hands[seat];
        if cards.windows(2).any(|w| w[0] == w[1]) || cards.iter().any(|c| !hand.contains(c)) {
            return Err("Invalid selection");
        }
        r.check(rules, &cards)?;
        r.step += 1;
        if r.tribute > 0 {
            let k = r.tribute;
            let other = r.tribute_partner();
            hand.retain(|c| !cards.contains(c));
            let low = &mut self.hands[other];
            let high = low.split_off(low.len() - k);
            low.extend(cards);
            low.sort_unstable();
            self.hands[seat].extend(high);
            self.hands[seat].sort_unstable();
            if k == 2 && n >= 4 {
                r.tribute = 1;
                r.turn = r.previous[1];
            } else {
                r.tribute = 0;
                r.turn = r.previous[n - 1];
                r.note = "Tribute exchanged".into();
            }
            return Ok(());
        }
        if r.cleared {
            r.cleared = false;
            r.pile.clear();
        }
        r.opening = false;
        let mut clear = false;
        let passed = cards.is_empty();
        if passed {
            r.passed[seat] = true;
            r.note = format!("{name} passed");
        } else {
            hand.retain(|c| !cards.contains(c));
            r.counts[seat] = hand.len();
            r.note = format!("{name} played {}", play_label(&cards));
            r.owner = seat;
            r.pile.push(cards);
            for (i, event) in r.specials(rules).enumerate() {
                let description = match event {
                    Special::Revolution => {
                        r.revolution = !r.revolution;
                        "Revolution"
                    }
                    Special::JackBack => {
                        r.jack = !r.jack;
                        "Jack back"
                    }
                    Special::EightClear => {
                        clear = true;
                        "8 clear"
                    }
                    Special::SpadeReversal => {
                        clear = true;
                        "3♠ reversal"
                    }
                };
                if i == 0 {
                    r.note = name.to_owned();
                }
                r.note.push_str("  ·  ");
                r.note.push_str(description);
            }
            if hand.is_empty() {
                r.places.push(seat);
                if rules.downfall
                    && r.places.len() == 1
                    && let Some(&president) = r.previous.first()
                    && president != seat
                {
                    r.fallen = Some(president);
                    // Discard privately. These cards never join the pile or trigger a rule.
                    self.hands[president].clear();
                    r.counts[president] = 0;
                    r.passed[president] = false;
                }
                if r.over() {
                    r.places.extend((0..n).filter(|&i| r.counts[i] > 0));
                    r.places.extend(r.fallen);
                    return Ok(());
                }
            }
        }
        let next = |from| (1..=n).map(move |i| (from + i) % n);
        if !clear
            && let Some(i) = next(seat).find(|&i| i != r.owner && !r.passed[i] && r.counts[i] > 0)
        {
            r.turn = i;
            return Ok(());
        }
        r.turn = if r.counts[r.owner] > 0 {
            r.owner
        } else {
            next(r.owner).find(|&i| r.counts[i] > 0).unwrap()
        };
        r.passed = [false; MAX_PLAYERS];
        if passed {
            r.pile.clear();
        } else {
            // Keep a final play visible even if the previous leader went
            // out and every other player had already passed.
            r.cleared = true;
        }
        r.jack = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table(hands: Vec<Vec<Card>>) -> (Dealer, Round) {
        let mut r = Round::default();
        for (i, h) in hands.iter().enumerate() {
            r.counts[i] = h.len();
        }
        (Dealer { hands }, r)
    }

    #[test]
    fn reject_invalid_moves_without_touching_state() {
        let (mut d, mut r) = table(vec![vec![0, 1, 4], vec![8, 9, 10]]);
        let rules = Rules::default();
        r.opening = true;
        for (i, cards) in [
            (0, vec![]),
            (1, vec![8]),
            (0, vec![0, 0]),
            (0, vec![1]),
            (0, vec![0, 8]),
            (0, vec![0, 4]),
        ] {
            assert!(d.act(&mut r, rules, i, cards, "A").is_err());
            assert_eq!(r.step, 0);
            assert_eq!(d.hands[0], [0, 1, 4]);
        }
        d.act(&mut r, rules, 0, vec![0, 1], "A").unwrap();
        assert!(r.check(rules, &[9]).is_err());
        assert!(r.check(rules, &[8, 9]).is_ok());
    }

    #[test]
    fn runs_match_shape_length_and_starting_rank_across_suits() {
        let rules = Rules::default();
        let (mut d, mut r) = table(vec![vec![3, 7, 11, 40], vec![6, 10, 14, 18, 42]]);
        // Tap the 3, 4, 5 of spades out of order. The reply can be in hearts.
        d.act(&mut r, rules, 0, vec![11, 3, 7], "A").unwrap();
        assert_eq!(r.top(), [3, 7, 11]);
        for bad in [
            &[2, 6, 10][..], // equal start
            &[6, 10, 15],    // mixed suits
            &[6, 14, 18],    // gap
            &[6, 10],
            &[6, 10, 14, 18], // count
            &[12, 13, 14],    // triple
            &[44, 48, JOKER],
        ] {
            assert!(r.check(rules, bad).is_err(), "{bad:?}");
        }
        let replies = r.moves(rules, &d.hands[1]);
        assert_eq!(replies, [vec![6, 10, 14], vec![10, 14, 18]]);
        for level in [Level::Easy, Level::Medium, Level::Hard] {
            assert!(replies.contains(&r.choose(rules, &d.hands[1], level)));
        }
        d.act(&mut r, rules, 1, vec![6, 10, 14], "B").unwrap();
        assert!(r.check(rules, &[1, 5, 9]).is_err());
        r.revolution = true;
        assert!(r.check(rules, &[1, 5, 9]).is_ok());
        assert!(r.check(rules, &[8, 12, 16]).is_err());
        d.act(&mut r, rules, 0, vec![], "A").unwrap();
        assert!(r.top().is_empty());
        assert!(r.check(rules, &[12, 13, 14]).is_ok());
        r.pile.push(vec![0, 1, 2]);
        r.revolution = false;
        assert!(r.check(rules, &[6, 10, 14]).is_err());
    }

    #[test]
    fn runs_respect_opening_option_and_rank_limits() {
        let rules = Rules::default();
        let r = Round {
            opening: true,
            ..Default::default()
        };
        let diamonds: Vec<_> = (0..JOKER).step_by(4).collect();
        assert!(r.check(rules, &[3, 7, 11]).is_err());
        assert!(r.check(rules, &diamonds).is_ok());
        assert_eq!(
            r.moves(rules, &diamonds)
                .iter()
                .filter(|p| is_run(p))
                .count(),
            11
        );
        let off = Rules {
            runs: false,
            ..rules
        };
        assert!(r.check(off, &diamonds[..3]).is_err());
        assert_eq!(r.moves(off, &diamonds), [vec![0]]);
        assert!(!is_run(&[0, 4, 48]));
        assert!(!is_run(&[0, 4, 4]));
        assert!(!is_run(&[44, 48, JOKER]));
        assert!(!rules.valid_play(&[JOKER, JOKER + 1]));
        assert!(is_run(&[43, 47, 51])); // K, A, 2
        let (mut d, mut r) = table(vec![diamonds.clone(), vec![1], vec![2]]);
        d.act(&mut r, rules, 0, diamonds, "A").unwrap();
        assert_eq!(r.finishers(), [0]);
        assert_eq!(r.turn, 1);
        assert!(r.cleared);
    }

    #[test]
    fn runs_trigger_eight_and_jack_but_never_four_of_a_kind() {
        let rules = Rules {
            jack: true,
            ..Default::default()
        };
        let (mut d, mut r) = table(vec![vec![0, 24, 28, 32, 36], vec![1, 13, 17, 21, 25]]);
        d.act(&mut r, rules, 0, vec![24, 28, 32, 36], "A").unwrap();
        assert!(r.jack && !r.revolution && r.reversed());
        d.act(&mut r, rules, 1, vec![13, 17, 21, 25], "B").unwrap();
        assert!(r.cleared && !r.reversed());
        assert_eq!(r.turn, 1);
        assert_eq!(r.specials(rules).collect::<Vec<_>>(), [Special::EightClear]);
    }

    #[test]
    fn revolution_persists_but_jack_expires_on_clear() {
        let rules = Rules {
            jack: true,
            ..Default::default()
        };
        let (mut d, mut r) = table(vec![vec![4, 32, 33, 34, 35], vec![0, 24, 25, 26, 27]]);
        d.act(&mut r, rules, 0, vec![32, 33, 34, 35], "A").unwrap();
        assert!(r.revolution && r.jack && !r.reversed());
        assert!(r.check(rules, &[24, 25, 26, 27]).is_err());
        d.act(&mut r, rules, 1, vec![], "B").unwrap();
        assert!(r.reversed() && r.top().is_empty() && !r.jack);
        d.act(&mut r, rules, 0, vec![4], "A").unwrap();
        assert!(r.check(rules, &[0]).is_ok());
        assert!(r.check(rules, &[24]).is_err());
    }

    #[test]
    fn joker_counter_and_eight_clear_reset_passes() {
        let (mut d, mut r) = table(vec![vec![JOKER, 9], vec![8, 10], vec![2, 3, 20]]);
        let rules = Rules::default();
        d.act(&mut r, rules, 0, vec![JOKER], "A").unwrap();
        d.act(&mut r, rules, 1, vec![], "B").unwrap();
        assert_eq!(r.moves(rules, &d.hands[2]), vec![vec![3]]);
        assert!(
            r.check(
                Rules {
                    counter: false,
                    ..rules
                },
                &[3]
            )
            .is_err()
        );
        d.act(&mut r, rules, 2, vec![3], "C").unwrap();
        assert!(r.top().is_empty() && !r.passed[1] && r.turn == 2);
        d.act(&mut r, rules, 2, vec![20], "C").unwrap();
        assert!(r.top().is_empty() && r.turn == 2);
    }

    #[test]
    fn finished_leader_hands_off_to_next_active_player() {
        let (mut d, mut r) = table(vec![vec![0], vec![12, 13], vec![24, 25]]);
        for (i, play) in [vec![0], vec![], vec![]].into_iter().enumerate() {
            d.act(&mut r, Rules::default(), i, play, "P").unwrap();
        }
        assert!(r.turn == 1 && r.top().is_empty());
        assert_eq!(r.places, [0]);
    }

    #[test]
    fn tribute_accepts_mixed_ranks_and_only_swaps_the_two_pairs() {
        let (mut d, mut r) = table(vec![
            vec![0, 4, 31],
            vec![1, 16, 52],
            vec![2, 12, 24],
            vec![8, 15, 25],
            vec![7, 29, 42],
            vec![5, 33, 47],
        ]);
        r.previous = vec![2, 4, 0, 3, 5, 1];
        r.tribute = 2;
        r.turn = 2;
        let rules = Rules::default();
        let before = d.hands.clone();
        for (who, cards) in [
            (4, vec![7]),
            (2, vec![]),
            (2, vec![12]),
            (2, vec![24, 24]),
            (2, vec![1, 12]),
        ] {
            assert!(d.act(&mut r, rules, who, cards, "P").is_err());
            assert_eq!(r.step, 0);
            assert_eq!(d.hands, before);
        }
        d.act(&mut r, rules, 2, vec![24, 12], "P").unwrap();
        assert_eq!(d.hands[2], [2, 16, 52]);
        assert_eq!(d.hands[1], [1, 12, 24]);
        assert_eq!((r.turn, r.tribute), (4, 1));
        d.act(&mut r, rules, 4, vec![42], "VP").unwrap();
        assert_eq!(d.hands[4], [7, 29, 47]);
        assert_eq!(d.hands[5], [5, 33, 42]);
        for i in [0, 3] {
            assert_eq!(d.hands[i], before[i]);
        }
        assert_eq!((r.turn, r.tribute, r.step), (1, 0, 2));
        assert!(r.pile.is_empty() && !r.revolution && !r.jack);
    }

    #[test]
    fn passes_preserve_whole_stack_and_a_clear_starts_a_new_one() {
        let (mut d, mut r) = table(vec![vec![0, 1, 8, 9], vec![4, 5, 24], vec![12, 16]]);
        let rules = Rules::default();
        d.act(&mut r, rules, 0, vec![0, 1], "A").unwrap();
        d.act(&mut r, rules, 1, vec![4, 5], "B").unwrap();
        d.act(&mut r, rules, 2, vec![], "C").unwrap();
        assert_eq!(r.pile, [vec![0, 1], vec![4, 5]]);
        assert_eq!(r.top(), [4, 5]);
        d.act(&mut r, rules, 0, vec![], "A").unwrap();
        assert!(r.pile.is_empty());
        d.act(&mut r, rules, 1, vec![24], "B").unwrap();
        assert_eq!(r.pile, [vec![24]]);
    }

    #[test]
    fn downfall_reserves_scum_and_preserves_the_remaining_contest() {
        let rules = Rules {
            downfall: true,
            ..Default::default()
        };
        let (mut d, mut r) = table(vec![vec![4], vec![20, 52], vec![8], vec![12], vec![16]]);
        r.number = 2;
        r.previous = vec![1, 2, 3, 4, 0];
        d.act(&mut r, rules, 0, vec![4], "A").unwrap();
        assert_eq!((r.fallen, r.place(1), r.turn), (Some(1), Some(4), 2));
        assert!(d.hands[1].is_empty() && !r.over());
        assert_eq!(r.defending_place(1), None);
        assert_eq!(r.defending_place(2), Some(1));
        assert_eq!(r.top(), [4]);
        assert!(d.act(&mut r, rules, 1, vec![52], "B").is_err());
        d.act(&mut r, rules, 2, vec![8], "C").unwrap();
        assert_eq!(r.finishers(), [0, 2]);
        d.act(&mut r, rules, 3, vec![12], "D").unwrap();
        assert!(r.over());
        assert_eq!(r.finishers(), [0, 2, 3]);
        assert_eq!(r.places, [0, 2, 3, 4, 1]);
        let next = d.deal(5, rules, Some(&r));
        assert_eq!((next.turn, next.tribute_partner()), (0, 1));
        assert!(next.fallen.is_none());
        let no_exchange = d.deal(
            5,
            Rules {
                exchange: false,
                ..rules
            },
            Some(&r),
        );
        assert_eq!(no_exchange.turn, 1);
    }

    #[test]
    fn downfall_needs_a_defending_president_and_a_different_winner() {
        assert!(!Rules::default().downfall);
        for (enabled, previous) in [
            (true, vec![]),
            (true, vec![0, 1, 2]),
            (false, vec![1, 2, 0]),
        ] {
            let (mut d, mut r) = table(vec![vec![0], vec![4], vec![8]]);
            let rules = Rules {
                downfall: enabled,
                ..Default::default()
            };
            r.number = if previous.is_empty() { 1 } else { 2 };
            r.previous = previous;
            d.act(&mut r, rules, 0, vec![0], "A").unwrap();
            assert!(!r.over() && r.fallen.is_none());
            d.act(&mut r, rules, 1, vec![4], "B").unwrap();
            assert_eq!(r.places, [0, 1, 2]);
            assert!(r.fallen.is_none());
        }
    }

    #[test]
    fn small_tables_end_as_soon_as_all_ranks_are_known() {
        for n in [2, 3] {
            let (mut d, mut r) = table(vec![vec![20], vec![0], vec![1]][..n].to_vec());
            r.number = 2;
            r.previous = (0..n).rev().collect();
            d.act(
                &mut r,
                Rules {
                    downfall: true,
                    ..Default::default()
                },
                0,
                vec![20],
                "A",
            )
            .unwrap();
            assert!(r.over());
            assert_eq!(r.finishers(), [0]);
            assert_eq!(r.fallen, Some(n - 1));
            assert_eq!(r.places, (0..n).collect::<Vec<_>>());
        }
    }

    #[test]
    fn bots_finish_all_tables_with_and_without_variants() {
        for bits in 0..512 {
            let on = |b| bits & (1 << b) != 0;
            let rules = Rules {
                revolution: on(0),
                eight: on(1),
                joker: on(2),
                counter: on(3),
                exchange: on(4),
                jack: on(5),
                opening: on(6),
                downfall: on(7),
                runs: on(8),
            };
            for n in 2..=MAX_PLAYERS {
                let mut d = Dealer::default();
                let mut previous = None;
                for _ in 0..2 {
                    let mut r = d.deal(n, rules, previous.as_ref());
                    let mut all: Vec<_> = d.hands.iter().flatten().copied().collect();
                    all.sort_unstable();
                    assert_eq!(all, (0..52 + rules.joker as u8).collect::<Vec<_>>());
                    while !r.over() {
                        let i = r.turn;
                        assert!(r.step < 54 * n as u32 && !r.passed[i] && r.counts[i] > 0);
                        let level = [Level::Easy, Level::Medium, Level::Hard][i % 3];
                        let play = r.choose(rules, &d.hands[i], level);
                        d.act(&mut r, rules, i, play, "Bot").unwrap();
                    }
                    let dethroned =
                        rules.downfall && r.previous.first().is_some_and(|&p| p != r.places[0]);
                    assert_eq!(r.fallen.is_some(), dethroned);
                    if dethroned {
                        assert_eq!(r.places.last(), r.previous.first());
                    }
                    let mut places = r.places.clone();
                    places.sort_unstable();
                    assert_eq!(places, (0..n).collect::<Vec<_>>());
                    previous = Some(r);
                }
            }
        }
    }
}
