// Derive cues from the same public state on the host and each guest. A repeated
// snapshot (for example after a disconnect) shouldn't replay the last sound.
use crate::{
    ui::Game,
    voice::{self, Line},
};
use bevy::prelude::*;
use president::game::{Round, Rules, Special};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cue {
    Deal,
    Play,
    Tap,
    Pass,
    Sweep,
    Finish,
    Eight,
    Revolution,
    Reversal,
    Jack,
    Winner,
    Out,
    Downfall,
}
const COUNT: usize = Cue::Downfall as usize + 1;
const CLIPS: [&[u8]; COUNT] = [
    include_bytes!("../assets/sfx/deal.wav"),
    include_bytes!("../assets/sfx/play.wav"),
    include_bytes!("../assets/sfx/tap.wav"),
    include_bytes!("../assets/sfx/pass.wav"),
    include_bytes!("../assets/sfx/sweep.wav"),
    include_bytes!("../assets/sfx/finish.wav"),
    include_bytes!("../assets/sfx/eight.wav"),
    include_bytes!("../assets/sfx/revolution.wav"),
    include_bytes!("../assets/sfx/reversal.wav"),
    include_bytes!("../assets/sfx/jack.wav"),
    include_bytes!("../assets/sfx/winner.wav"),
    include_bytes!("../assets/sfx/out.wav"),
    include_bytes!("../assets/sfx/downfall.wav"),
];

#[derive(Default)]
pub(crate) struct Feedback {
    number: u32,
    step: u32,
    cards: usize,
    tribute: bool,
    selection: Vec<u8>,
    muted: bool,
    voice_off: bool,
    pending: VecDeque<Cue>,
    spacing: f32,
    speech: VecDeque<Line>,
}

impl Feedback {
    fn update(&mut self, g: &Game, dt: f32) -> Option<Cue> {
        self.spacing -= dt;
        let round = g.room.table.round.as_ref();
        let selected = g.selected.as_slice();
        let muted = g.muted;
        let voice_off = g.voice_off;
        let reset = round.map(|r| r.number).unwrap_or_default() != self.number;
        if reset || muted {
            self.pending.clear();
            self.spacing = 0.;
        }
        if reset || muted || voice_off {
            self.speech.clear();
        }
        self.voice_off = voice_off;
        let unmuted = self.muted && !muted;
        self.muted = muted;
        let Some(r) = round else {
            self.number = 0;
            self.selection.clear();
            return unmuted.then_some(Cue::Tap);
        };
        let cards = r.counts.iter().sum();
        let cue = if self.number != r.number {
            Some(Cue::Deal)
        } else if self.step != r.step {
            if self.tribute {
                Some(Cue::Play)
            } else if cards < self.cards && !muted {
                let (events, lines) = highlights(r, g.room.table.rules, g.room.me);
                if events.is_empty() {
                    Some(Cue::Play)
                } else {
                    self.pending.extend(events);
                    if !voice_off {
                        self.speech.extend(lines);
                    }
                    None
                }
            } else if r.pile.is_empty() {
                Some(Cue::Sweep)
            } else {
                Some(Cue::Pass)
            }
        } else if self.selection != selected || unmuted {
            Some(Cue::Tap)
        } else {
            None
        };
        self.number = r.number;
        self.cards = cards;
        self.step = r.step;
        self.tribute = r.tribute > 0;
        self.selection.clear();
        self.selection.extend_from_slice(selected);
        if self.spacing <= 0.
            && let Some(effect) = self.pending.pop_front()
        {
            self.spacing = match effect {
                Cue::Winner if self.pending.front() == Some(&Cue::Downfall) => 1.1,
                Cue::Downfall => 0.85,
                _ => 0.38,
            };
            return Some(effect);
        }
        cue.filter(|_| !muted)
    }
}

// Each move can trigger several effects and spoken lines in play order.
fn highlights(r: &Round, rules: Rules, me: usize) -> (Vec<Cue>, Vec<Line>) {
    let mut sounds = Vec::new();
    let mut words = Vec::new();
    for event in r.specials(rules) {
        let (cue, call) = match event {
            Special::Revolution => (Cue::Revolution, Line::Revolution),
            Special::EightClear => (Cue::Eight, Line::Eight),
            Special::JackBack => (Cue::Jack, Line::Jack),
            Special::SpadeReversal => (Cue::Reversal, Line::Reversal),
        };
        sounds.push(cue);
        words.push(call);
    }
    // The last seat is assigned a place automatically with cards still in hand.
    if r.counts[r.owner] == 0
        && let Some(place) = r.places.iter().position(|&i| i == r.owner)
    {
        let you = r.owner == me;
        if place == 0 {
            sounds.push(Cue::Winner);
            words.push(if you { Line::President } else { Line::Winner });
            if let Some(fallen) = r.fallen {
                sounds.push(Cue::Downfall);
                words.push(if fallen == me {
                    Line::Fallen
                } else {
                    Line::Downfall
                });
            }
        } else {
            sounds.push(Cue::Out);
            words.push(if you {
                Line::Out
            } else {
                Line::placement(place)
            });
        }
    }
    if r.over() {
        sounds.push(Cue::Finish);
    }
    (sounds, words)
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
pub(crate) struct Clips(Vec<Handle<AudioSource>>);

#[cfg(not(target_arch = "wasm32"))]
#[derive(Component)]
pub(crate) struct Spoken;

#[cfg(not(target_arch = "wasm32"))]
pub fn install(app: &mut App) {
    app.add_systems(
        Startup,
        |mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>| {
            commands.insert_resource(Clips(
                CLIPS
                    .into_iter()
                    .chain(voice::CLIPS.iter().copied())
                    .map(|data| assets.add(AudioSource { bytes: data.into() }))
                    .collect(),
            ));
        },
    );
}
#[cfg(target_arch = "wasm32")]
pub fn install(_: &mut App) {}

pub(crate) fn play(
    g: Res<Game>,
    time: Res<Time>,
    mut prev: Local<Feedback>,
    #[cfg(not(target_arch = "wasm32"))] active: Query<(Entity, Has<Spoken>), With<AudioPlayer>>,
    #[cfg(not(target_arch = "wasm32"))] mut commands: Commands,
    #[cfg(not(target_arch = "wasm32"))] clips: Res<Clips>,
) {
    let number = g.room.table.round.as_ref().map_or(0, |r| r.number);
    let stop_all = (g.muted && !prev.muted) || (prev.number != 0 && number != prev.number);
    let stop_voice = stop_all || (g.voice_off && !prev.voice_off);
    let effect = prev.update(&g, time.delta_secs());

    // Wait for playback to finish, including asynchronous browser decoding.
    // Frame time alone can drift from the audio device on a slow or hidden tab.
    #[cfg(not(target_arch = "wasm32"))]
    let busy = {
        let mut busy = false;
        for (id, spoken) in &active {
            if stop_all || (spoken && stop_voice) {
                commands.entity(id).try_despawn();
            } else {
                busy |= spoken;
            }
        }
        busy
    };
    #[cfg(target_arch = "wasm32")]
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        fn stopTableSounds(voice_only: bool);
        fn tableVoiceBusy() -> bool;
        fn tableSound(index: usize, data: &[u8], rate: f32, spoken: bool);
    }
    #[cfg(target_arch = "wasm32")]
    let busy = {
        if stop_voice {
            stopTableSounds(!stop_all);
        }
        !prev.speech.is_empty() && tableVoiceBusy()
    };
    let speech = if busy { None } else { prev.speech.pop_front() };
    let fx = effect.map(|cue| {
        let rate = match cue {
            Cue::Play => [1., 0.95, 1.08, 1.03][prev.step as usize % 4],
            Cue::Tap if g.selected.is_empty() => 0.85,
            _ => 1.,
        };
        (cue as usize, rate)
    });
    let spoken = speech.map(|line| (COUNT + line as usize, 1.));
    for (index, rate) in fx.into_iter().chain(spoken) {
        let is_voice = index >= COUNT;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut player = commands.spawn((
                AudioPlayer::new(clips.0[index].clone()),
                PlaybackSettings::DESPAWN.with_speed(rate),
            ));
            if is_voice {
                player.insert(Spoken);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let data = if is_voice {
                voice::CLIPS[index - COUNT]
            } else {
                CLIPS[index]
            };
            tableSound(index, data, rate, is_voice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use president::game::{Dealer, JOKER};

    fn start(hands: Vec<Vec<u8>>) -> (Game, Dealer, Feedback) {
        let mut game = Game::default();
        game.voice_off = true;
        game.room.table.resize(hands.len());
        let mut round = Round {
            number: 1,
            ..default()
        };
        for (count, hand) in round.counts.iter_mut().zip(&hands) {
            *count = hand.len();
        }
        game.room.table.round = Some(round);
        let mut audio = Feedback::default();
        assert_eq!(audio.update(&game, 0.), Some(Cue::Deal));
        (game, Dealer { hands }, audio)
    }

    fn act(game: &mut Game, dealer: &mut Dealer, cards: &[u8]) {
        let t = &mut game.room.table;
        let round = t.round.as_mut().unwrap();
        dealer
            .act(round, t.rules, round.turn, cards.to_vec(), "A")
            .unwrap();
    }

    #[test]
    fn cues_fire_once_and_muting_advances_state() {
        let (mut game, mut d, mut audio) = start(vec![vec![0, 8], vec![4], vec![12]]);
        assert_eq!(audio.update(&game, 0.), None);
        game.selected.push(0);
        assert_eq!(audio.update(&game, 0.), Some(Cue::Tap));
        game.selected.clear();
        act(&mut game, &mut d, &[0]);
        assert_eq!(audio.update(&game, 0.), Some(Cue::Play));
        act(&mut game, &mut d, &[]);
        assert_eq!(audio.update(&game, 0.), Some(Cue::Pass));
        act(&mut game, &mut d, &[]);
        assert_eq!(audio.update(&game, 0.), Some(Cue::Sweep));
        game.muted = true;
        act(&mut game, &mut d, &[8]);
        assert_eq!(audio.update(&game, 0.), None);
        game.muted = false;
        assert_eq!(audio.update(&game, 1.), Some(Cue::Tap));
        assert_eq!(audio.update(&game, 1.), None);
    }

    #[test]
    fn special_winning_play_is_ordered_on_host_and_guest() {
        let (mut game, mut d, mut audio) = start(vec![vec![20, 21, 22, 23], vec![8], vec![9]]);
        act(&mut game, &mut d, &[20, 21, 22, 23]);
        let t = &game.room.table;
        let r = t.round.as_ref().unwrap();
        assert!(r.cleared && r.revolution);
        assert_eq!(
            highlights(r, t.rules, 0).1,
            [Line::Revolution, Line::Eight, Line::President]
        );
        assert_eq!(
            highlights(r, t.rules, 1).1,
            [Line::Revolution, Line::Eight, Line::Winner]
        );
        assert_eq!(audio.update(&game, 0.), Some(Cue::Revolution));
        assert_eq!(audio.update(&game, 0.1), None);
        assert_eq!(audio.update(&game, 0.3), Some(Cue::Eight));
        assert_eq!(audio.update(&game, 0.4), Some(Cue::Winner));
        assert_eq!(audio.update(&game, 1.), None);
        act(&mut game, &mut d, &[8]);
        assert_eq!(audio.update(&game, 1.), Some(Cue::Out));
        assert_eq!(audio.update(&game, 1.), Some(Cue::Finish));
        assert_eq!(audio.update(&game, 1.), None);
        let r = game.room.table.round.as_ref().unwrap();
        assert_eq!(r.places, [0, 1, 2]);
        assert_eq!(highlights(r, game.room.table.rules, 2).1, [Line::Second]);
    }

    #[test]
    fn counter_requires_a_joker_and_pass_never_replays_a_jack() {
        let (mut game, mut d, mut audio) =
            start(vec![vec![0, JOKER], vec![3, 32, 33, 34, 35, 40], vec![4]]);
        game.room.table.rules.jack = true;
        act(&mut game, &mut d, &[JOKER]);
        assert_eq!(audio.update(&game, 1.), Some(Cue::Play));
        act(&mut game, &mut d, &[3]);
        assert_eq!(audio.update(&game, 1.), Some(Cue::Reversal));
        act(&mut game, &mut d, &[32, 33, 34, 35]);
        assert_eq!(audio.update(&game, 1.), Some(Cue::Revolution));
        assert_eq!(audio.update(&game, 1.), Some(Cue::Jack));
        act(&mut game, &mut d, &[]);
        assert_eq!(audio.update(&game, 1.), Some(Cue::Pass));
        assert_eq!(audio.update(&game, 1.), None);
    }

    #[test]
    fn disabled_rules_and_muting_cancel_pending_effects() {
        for enabled in [true, false] {
            let (mut game, mut d, mut audio) = start(vec![vec![20, 21, 22, 23, 24], vec![8]]);
            game.room.table.rules.eight = enabled;
            game.room.table.rules.revolution = enabled;
            act(&mut game, &mut d, &[20, 21, 22, 23]);
            assert_eq!(
                audio.update(&game, 0.),
                Some(if enabled { Cue::Revolution } else { Cue::Play })
            );
            game.muted = true;
            assert_eq!(audio.update(&game, 1.), None);
            game.muted = false;
            assert_eq!(audio.update(&game, 1.), Some(Cue::Tap));
            assert_eq!(audio.update(&game, 1.), None);
        }
    }

    #[test]
    fn jack_is_announced_when_it_takes_an_uncontested_pile() {
        let (mut game, mut d, mut audio) = start(vec![vec![0, 1], vec![4, 32, 40], vec![8]]);
        game.room.table.rules.jack = true;
        // Seat one leads, seat two goes out, and seat zero passes.
        game.room.table.round.as_mut().unwrap().turn = 1;
        act(&mut game, &mut d, &[4]);
        audio.update(&game, 1.);
        act(&mut game, &mut d, &[8]);
        audio.update(&game, 1.);
        act(&mut game, &mut d, &[]);
        audio.update(&game, 1.);
        act(&mut game, &mut d, &[32]);
        assert!(game.room.table.round.as_ref().unwrap().top().is_empty());
        assert_eq!(audio.update(&game, 1.), Some(Cue::Jack));
    }

    #[test]
    fn downfall_follows_a_winning_clear_once_and_skips_the_next_finisher() {
        let (mut game, mut dealer, mut audio) = start(vec![vec![20], vec![4], vec![12], vec![16]]);
        game.room.table.rules.downfall = true;
        let round = game.room.table.round.as_mut().unwrap();
        round.number = 2;
        round.previous = vec![1, 2, 3, 0];
        assert_eq!(audio.update(&game, 1.), Some(Cue::Deal));
        act(&mut game, &mut dealer, &[20]);
        let t = &game.room.table;
        let r = t.round.as_ref().unwrap();
        assert_eq!(r.turn, 2);
        assert_eq!(
            highlights(r, t.rules, 1).1,
            [Line::Eight, Line::Winner, Line::Fallen]
        );
        assert_eq!(
            highlights(r, t.rules, 0).1,
            [Line::Eight, Line::President, Line::Downfall]
        );
        for cue in [Cue::Eight, Cue::Winner, Cue::Downfall] {
            assert_eq!(audio.update(&game, 1.2), Some(cue));
        }
        assert_eq!(audio.update(&game, 2.), None);
        act(&mut game, &mut dealer, &[12]);
        assert_eq!(audio.update(&game, 1.), Some(Cue::Out));
        assert_eq!(audio.update(&game, 1.), Some(Cue::Finish));
        assert_eq!(audio.update(&game, 1.), None);
    }

    #[test]
    fn queued_lines_clear_on_mute_or_round_change() {
        for action in ["voice", "sound", "deal", "leave"] {
            let (mut game, mut dealer, mut audio) = start(vec![vec![20], vec![0], vec![8]]);
            game.voice_off = false;
            act(&mut game, &mut dealer, &[20]);
            assert_eq!(audio.update(&game, 0.), Some(Cue::Eight));
            assert_eq!(audio.speech, [Line::Eight, Line::President]);
            audio.update(&game, 0.01);
            assert_eq!(audio.speech.len(), 2);
            match action {
                "voice" => game.voice_off = true,
                "sound" => game.muted = true,
                "deal" => game.room.table.round.as_mut().unwrap().number += 1,
                _ => game.room.table.round = None,
            }
            audio.update(&game, 0.01);
            assert!(audio.speech.is_empty());
            game.voice_off = false;
            game.muted = false;
            audio.update(&game, 0.01);
            assert!(audio.speech.is_empty());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_player_serializes_lines_and_voice_switch_keeps_effects() {
        use bevy::audio::Decodable;
        for &bytes in voice::CLIPS {
            let clip = AudioSource {
                bytes: bytes.into(),
            };
            assert!(clip.decoder().count() > 8_000);
        }
        // Without the audio plugin a player remains alive until explicitly
        // despawned. This simulates playback without requiring a sound card.
        let (mut game, mut dealer, _) = start(vec![vec![20], vec![0], vec![8]]);
        game.voice_off = false;
        let mut app = App::new();
        app.init_resource::<Assets<AudioSource>>()
            .init_resource::<Time>()
            .insert_resource(game)
            .add_systems(Update, play);
        install(&mut app);
        app.update();
        act(
            &mut app.world_mut().resource_mut::<Game>(),
            &mut dealer,
            &[20],
        );
        app.update();
        let mut spoken = app
            .world_mut()
            .query_filtered::<(Entity, &AudioPlayer), With<Spoken>>();
        let (first, player) = spoken.single(app.world()).unwrap();
        let handles = &app.world().resource::<Clips>().0;
        assert_eq!(player.0, handles[COUNT + Line::Eight as usize]);
        app.update();
        assert_eq!(spoken.single(app.world()).unwrap().0, first);
        app.world_mut().despawn(first);
        app.update();
        let (_, player) = spoken.single(app.world()).unwrap();
        assert_eq!(
            player.0,
            app.world().resource::<Clips>().0[COUNT + Line::President as usize]
        );
        app.world_mut().resource_mut::<Game>().voice_off = true;
        app.update();
        assert_eq!(spoken.iter(app.world()).count(), 0);
        let mut players = app.world_mut().query::<&AudioPlayer>();
        assert!(players.iter(app.world()).count() > 0);
        app.world_mut().resource_mut::<Game>().muted = true;
        app.update();
        assert_eq!(players.iter(app.world()).count(), 0);
    }

    #[test]
    fn heads_up_last_eight_has_both_a_win_and_round_end() {
        let (mut game, mut d, mut audio) = start(vec![vec![20], vec![3]]);
        act(&mut game, &mut d, &[20]);
        for cue in [Cue::Eight, Cue::Winner, Cue::Finish] {
            assert_eq!(audio.update(&game, 1.), Some(cue));
        }
        assert_eq!(audio.update(&game, 1.), None);
    }
}
