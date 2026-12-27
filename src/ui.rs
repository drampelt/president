use crate::scene::{BACK, Layout, Pose};
use bevy::prelude::{Res, ResMut, Resource, Time};
use bevy_egui::{
    EguiContexts,
    egui::{Color32 as C, *},
};
use president::{
    game::{self, *},
    room::{Room, clean_name},
};

const IVORY: C = C::from_rgb(255, 247, 224);
const GOLD: C = C::from_rgb(249, 199, 105);
const NAVY: C = C::from_rgb(13, 31, 42);
const TINT: C = C::from_rgb(31, 57, 65);
const MUTED: C = C::from_rgb(175, 204, 200);
const GREEN: C = C::from_rgb(112, 229, 181);
const RED: C = C::from_rgb(255, 152, 140);

#[derive(Default, PartialEq)]
enum Page {
    #[default]
    Home,
    Lobby,
    Join,
}
#[derive(Default, PartialEq)]
enum Modal {
    #[default]
    None,
    Rules,
    Help,
    Leave,
    #[cfg(not(target_arch = "wasm32"))]
    Name,
}
#[derive(Default, Resource)]
pub struct Game {
    page: Page,
    modal: Modal,
    pub room: Room,
    pub selected: Vec<Card>,
    pub muted: bool,
    pub voice_off: bool,
    finished: usize,
    celebration: f32,
    invite: String,
    edit: String,
    // A host can add a suffix to duplicate names. Keep it local to that table.
    join_as: Option<String>,
    copied: f32,
    #[cfg(not(target_arch = "wasm32"))]
    clipboard: Option<arboard::Clipboard>,
    initialized: bool,
    round: u32,
    step: u32,
    clear_time: f32,
    before_trade: Vec<Card>,
    received: Vec<Card>,
    receipt_time: f32,
}
impl Game {
    pub fn setup(&mut self, host: bool) {
        self.page = Page::Lobby;
        if host {
            self.room.online(None)
        }
    }
    fn home(&mut self) {
        let mut fresh = Game {
            initialized: true,
            muted: self.muted,
            voice_off: self.voice_off,
            ..Default::default()
        };
        fresh.room.table.rules = self.room.table.rules;
        let name = self
            .join_as
            .take()
            .unwrap_or_else(|| self.room.table.players[0].name.clone());
        fresh.room.table.rename(0, &name);
        *self = fresh;
    }
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), vec2(w, h))
}
fn fitted_size(ui: &Ui, text: &str, size: f32, width: f32) -> f32 {
    let measured = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(size), IVORY);
    size * (width / measured.size().x).min(1.)
}
fn label(ui: &Ui, x: f32, y: f32, text: impl ToString, size: f32, color: C) {
    ui.painter().text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        text.to_string(),
        FontId::proportional(size),
        color,
    );
}
fn left(ui: &Ui, x: f32, y: f32, text: impl ToString, size: f32, color: C) {
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text.to_string(),
        FontId::proportional(size),
        color,
    );
}
fn heading(ui: &Ui, x: f32, y: f32, text: &str, size: f32) {
    ui.painter().text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        text,
        FontId::new(size, FontFamily::Name("Display".into())),
        IVORY,
    );
}
fn panel(ui: &Ui, r: Rect) {
    ui.painter()
        .rect_filled(r.translate(vec2(0., 7.)), 24, C::from_black_alpha(55));
    ui.painter().rect(
        r,
        22,
        NAVY,
        Stroke::new(1_f32, C::from_rgb(99, 120, 105)),
        StrokeKind::Inside,
    );
}
fn button(ui: &mut Ui, r: Rect, s: &str, bg: C) -> bool {
    let res = ui.interact(
        r,
        ui.id()
            .with((r.center().x.round() as i32, r.center().y.round() as i32, s)),
        Sense::click(),
    );
    let enabled = ui.is_enabled() && bg != C::TRANSPARENT;
    let color = if !enabled {
        TINT
    } else if res.is_pointer_button_down_on() {
        bg.gamma_multiply(0.8)
    } else if res.hovered() {
        bg.gamma_multiply(1.18)
    } else {
        bg
    };
    let pressed = res.is_pointer_button_down_on();
    let r = r.translate(vec2(0., if pressed { 2. } else { 0. }));
    if !pressed {
        ui.painter()
            .rect_filled(r.translate(vec2(0., 3.)), 12, C::from_black_alpha(55));
    }
    ui.painter().rect_filled(r, 12, color);
    let fg = if !enabled {
        C::from_rgb(117, 144, 146)
    } else if bg == GOLD || bg == GREEN {
        NAVY
    } else {
        IVORY
    };
    let size = if r.height() >= 48. { 19. } else { 16. };
    let size = fitted_size(ui, s, size, r.width() - 12.);
    label(ui, r.center().x, r.center().y, s, size, fg);
    if enabled && res.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    enabled && res.clicked()
}
fn crown(ui: &Ui, x: f32, y: f32, r: f32) {
    let v = |a: f32, b: f32| pos2(x + a * r, y + b * r);
    let p = ui.painter();
    for (a, b) in [(-1., -0.45), (0., -0.85), (1., -0.45)] {
        p.circle_filled(v(a, b), r * 0.11, GOLD);
        p.add(Shape::convex_polygon(
            vec![v(a, b), v(a * 0.74 - 0.36, 0.43), v(a * 0.74 + 0.36, 0.43)]
                .into_iter()
                .map(|p| pos2(p.x.clamp(x - r * 0.77, x + r * 0.77), p.y))
                .collect(),
            GOLD,
            Stroke::NONE,
        ));
    }
    p.add(Shape::convex_polygon(
        vec![v(-0.92, -0.22), v(0., 0.12), v(-0.1, 0.44), v(-0.76, 0.44)],
        GOLD,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![v(0.92, -0.22), v(0., 0.12), v(0.1, 0.44), v(0.76, 0.44)],
        GOLD,
        Stroke::NONE,
    ));
    p.line_segment([v(-0.74, 0.68), v(0.74, 0.68)], Stroke::new(r * 0.14, GOLD));
}
// Flecks arc away from the finisher, then fall and fade. The winner gets
// a larger gold burst. Nothing here intercepts pointer input.
fn celebrate(ui: &Ui, x: f32, y: f32, remaining: f32, winner: bool) {
    if remaining <= 0. {
        return;
    }
    let t = 1. - remaining / 1.5;
    let count = if winner { 36 } else { 18 };
    for i in 0..count {
        let a = i as f32 * 2.4;
        let d =
            (1. - (1. - t).powi(4)) * (34. + (i % 7) as f32 * 7.) * if winner { 1.55 } else { 1. };
        let center = pos2(
            x + d * a.cos(),
            y + d * 0.52 * a.sin() + 50. * t * t - 17. * t,
        );
        let dir = Vec2::angled(a + t * 10.) * 3.;
        let color = [GOLD, IVORY, if winner { GOLD } else { GREEN }][i % 3];
        ui.painter().line_segment(
            [center - dir, center + dir],
            Stroke::new(2.7_f32, color.gamma_multiply(1. - t * t)),
        );
    }
}
fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "dm".into(),
        FontData::from_static(include_bytes!("../assets/display.ttf")).into(),
    );
    fonts
        .families
        .insert(FontFamily::Name("Display".into()), vec!["dm".into()]);
    ctx.set_fonts(fonts);
}
pub fn draw(
    mut contexts: EguiContexts,
    mut g: ResMut<Game>,
    mut layout: ResMut<Layout>,
    time: Res<Time>,
    #[cfg(target_arch = "wasm32")] mut was_at_menu: bevy::prelude::Local<bool>,
) {
    let ctx = contexts.ctx_mut();
    #[cfg(target_arch = "wasm32")]
    if !g.initialized {
        #[wasm_bindgen::prelude::wasm_bindgen]
        extern "C" {
            fn gameReady();
        }
        if let Some(saved) = storage().and_then(|s| s.get_item(NAME_KEY).ok().flatten()) {
            let name = clean_name(&saved);
            if !name.is_empty() {
                g.room.table.rename(0, &name);
            }
        }
        gameReady();
    }
    if !g.initialized {
        fonts(ctx);
        g.initialized = true;
        #[cfg(target_arch = "wasm32")]
        if let Some(code) = web_sys::window()
            .and_then(|w| w.location().hash().ok())
            .filter(|s| s.len() > 1)
        {
            g.invite = code;
            g.page = Page::Join;
        }
        return;
    }
    g.room.tick(time.delta_secs());
    g.copied -= time.delta_secs();
    g.clear_time -= time.delta_secs();
    g.receipt_time -= time.delta_secs();
    g.celebration = (g.celebration - time.delta_secs()).max(0.);
    layout.items.clear();
    let sz = ctx.screen_rect().size();
    layout.size = bevy::math::Vec2::new(sz.x, sz.y);
    if sz.x < 300. || sz.y < 500. {
        return;
    }
    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        let (x, y) = (sz.x / 2., sz.y / 2.);
        let modal = g.modal != Modal::None || !g.room.error.is_empty();
        ui.add_enabled_ui(!modal, |ui| {
            if g.room.table.round.is_some() {
                play(ui, &mut g, &mut layout, x, y);
            } else {
                match g.page {
                    Page::Home => home(ui, &mut g, &mut layout, x, y, time.elapsed_secs()),
                    Page::Lobby => lobby(ui, &mut g, x, y),
                    Page::Join => join(ui, &mut g, x, y),
                }
            }
        });
        if modal {
            ui.painter()
                .rect_filled(ctx.screen_rect(), 0, C::from_black_alpha(148));
            if !g.room.error.is_empty() {
                panel(ui, rect(x, y, 336., 210.));
                heading(ui, x, y - 61., "Connection ended", 28.);
                label(
                    ui,
                    x,
                    y,
                    g.room.error.chars().take(40).collect::<String>(),
                    15.,
                    RED,
                );
                if button(ui, rect(x, y + 60., 270., 44.), "Back to menu", GOLD) {
                    g.home();
                }
            } else {
                dialog(ui, &mut g, x, y);
            }
        }
    });
    #[cfg(target_arch = "wasm32")]
    {
        #[wasm_bindgen::prelude::wasm_bindgen]
        extern "C" {
            fn setAtMenu(idle: bool);
        }
        let idle = g.page == Page::Home && g.modal == Modal::None && g.room.table.round.is_none();
        if idle != *was_at_menu {
            *was_at_menu = idle;
            setAtMenu(idle);
        }
    }
}
fn sound_toggle(ui: &mut Ui, g: &mut Game, r: Rect) {
    if button(ui, r, if g.muted { "Sound off" } else { "Sound on" }, TINT) {
        g.muted = !g.muted;
    }
}
fn home(ui: &mut Ui, g: &mut Game, layout: &mut Layout, x: f32, y: f32, t: f32) {
    sound_toggle(ui, g, rect(x * 2. - 63., 30., 110., 38.));
    let k = (y / 380.).min(x / 240.).clamp(0.76, 1.22);
    let top = y - 305. * k;
    crown(ui, x, top + 10., 23. * k);
    heading(ui, x, top + 85. * k, "President", 88. * k);
    let cy = top + 245. * k;
    for (i, face) in [53, 33, 38, 41, 46].into_iter().enumerate() {
        let j = i as f32 - 2.;
        let mut p = Pose::at(
            x + j * 62. * k,
            cy + j * j * 11. * k + 3. * (t * 1.4 + j * 0.6).sin(),
            80. + i as f32 * 12.,
            119. * k,
            -j * 0.24,
        );
        p.tilt = -0.17 + 0.045 * (t * 1.2 + j).sin();
        layout.add(
            200 + i as u64,
            face,
            p,
            Some(Pose::at(x, cy, 20., 90., 0.)),
            i as f32 * 0.06,
        );
    }
    let w = (x * 2. - 44.).min(372.);
    let by = top + 435. * k + if k < 0.9 { 9. } else { 0. };
    if button(ui, rect(x, by, w, 58.), "Play solo", GOLD) {
        g.setup(false)
    }
    if button(
        ui,
        rect(x - w * 0.255, by + 67., w * 0.49, 51.),
        "Host table",
        NAVY,
    ) {
        g.setup(true)
    }
    if button(
        ui,
        rect(x + w * 0.255, by + 67., w * 0.49, 51.),
        "Join table",
        NAVY,
    ) {
        g.page = Page::Join;
    }
    if button(ui, rect(x, by + 127., 166., 39.), "How to play", TINT) {
        g.modal = Modal::Help
    }
}
#[cfg(target_arch = "wasm32")]
const NAME_KEY: &str = "president.playerName";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn name(ui: &mut Ui, g: &mut Game, x: f32, y: f32, w: f32) {
    let s = &g.room.table.players[g.room.me].name;
    if button(ui, rect(x, y, w, 40.), &format!("{s}  ·  edit"), TINT) {
        g.edit = s.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            g.modal = Modal::Name;
        }
        #[cfg(target_arch = "wasm32")]
        if let Ok(Some(s)) = web_sys::window()
            .unwrap()
            .prompt_with_message_and_default("Your name", &g.edit)
        {
            g.edit = s;
            save_name(g);
        }
    }
}
fn save_name(g: &mut Game) {
    let name = clean_name(&g.edit);
    if !name.is_empty() {
        g.room.table.rename(0, &name);
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) = storage() {
            let _ = storage.set_item(NAME_KEY, &name);
        }
        g.room.sync();
    }
    g.modal = Modal::None;
}
fn lobby(ui: &mut Ui, g: &mut Game, x: f32, y: f32) {
    let w = (x * 2. - 24.).min(446.);
    let a = x - w / 2. + 22.;
    let b = x + w / 2. - 22.;
    let online = g.room.net.is_some();
    let host = !g.room.guest;
    let top = y - 304.;
    panel(ui, rect(x, y, w, 608.));
    heading(
        ui,
        x,
        top + 34.,
        if online {
            "Private table"
        } else {
            "Solo table"
        },
        34.,
    );
    if !host && g.room.me == 0 {
        label(ui, x, y, "Connecting to host…", 20., IVORY);
        if button(ui, rect(x, y + 100., w - 48., 46.), "Cancel", TINT) {
            g.home();
        }
        return;
    }
    if host {
        if online {
            let ready = !g.room.ticket.is_empty();
            let s = if !ready {
                "Connecting…"
            } else if g.copied > 0. {
                "Invite copied!"
            } else {
                "Copy invite"
            };
            if button(
                ui,
                rect(a + 64., top + 87., 128., 40.),
                s,
                if ready { GREEN } else { C::TRANSPARENT },
            ) {
                copy(g);
            }
        } else {
            left(ui, a, top + 87., "Players", 18., IVORY);
        }
        let count = g.room.table.players.len();
        let remove = count > 2 && g.room.table.players[count - 1].bot.is_some();
        if button(
            ui,
            rect(b - 122., top + 87., 44., 40.),
            "-",
            if remove { TINT } else { C::TRANSPARENT },
        ) {
            g.room.table.resize(count - 1);
            g.room.sync();
        }
        label(
            ui,
            b - 72.,
            top + 87.,
            g.room.table.players.len(),
            22.,
            GOLD,
        );
        if button(
            ui,
            rect(b - 22., top + 87., 44., 40.),
            "+",
            if count < MAX_PLAYERS {
                TINT
            } else {
                C::TRANSPARENT
            },
        ) {
            g.room.table.resize(count + 1);
            g.room.sync();
        }
    } else {
        label(
            ui,
            x,
            top + 88.,
            "Connected  ·  Waiting for host",
            17.,
            GREEN,
        );
    }
    label(
        ui,
        x,
        top + 134.,
        if online {
            "Friends take bot seats as they join"
        } else {
            "Tap a bot to change its difficulty"
        },
        15.,
        MUTED,
    );
    let spacing = (308. / (g.room.table.players.len() - 1) as f32).min(57.);
    for i in 0..g.room.table.players.len() {
        let cy = top + 172. + i as f32 * spacing;
        let p = &g.room.table.players[i];
        let own = i == g.room.me;
        let color = if own { GOLD } else { MUTED };
        ui.painter().circle_filled(pos2(a + 16., cy), 15., TINT);
        label(ui, a + 16., cy, i + 1, 15., color);
        if i == 0 && host {
            name(ui, g, a + 129., cy, 174.);
            label(ui, b - 44., cy, "You", 16., GOLD);
        } else {
            left(ui, a + 41., cy, &p.name, 16., IVORY);
            if let Some(level) = p.bot {
                if host {
                    if button(
                        ui,
                        rect(b - 62., cy, 124., 36.),
                        &format!("Bot  ·  {level:?}"),
                        TINT,
                    ) {
                        g.room.table.players[i].bot = Some(match level {
                            Level::Easy => Level::Medium,
                            Level::Medium => Level::Hard,
                            Level::Hard => Level::Easy,
                        });
                        g.room.sync();
                    }
                } else {
                    label(ui, b - 60., cy, format!("Bot  ·  {level:?}"), 16., MUTED);
                }
            } else {
                label(
                    ui,
                    b - 43.,
                    cy,
                    if own {
                        "You"
                    } else if i == 0 {
                        "Host"
                    } else {
                        "Joined"
                    },
                    16.,
                    GREEN,
                );
            }
        }
    }
    let foot = (b - a - 10.) / 2.;
    if button(
        ui,
        rect(a + foot / 2., top + 543., foot, 47.),
        "House rules",
        TINT,
    ) {
        g.modal = Modal::Rules;
    }
    if host
        && button(
            ui,
            rect(b - foot / 2., top + 543., foot, 47.),
            "Deal cards",
            GOLD,
        )
    {
        g.room.deal();
    }
    if button(
        ui,
        rect(
            if host { x } else { b - foot / 2. },
            if host { top + 585. } else { top + 543. },
            if host { 152. } else { foot },
            if host { 32. } else { 47. },
        ),
        "Back to menu",
        TINT,
    ) {
        g.home();
    }
}
fn copy(g: &mut Game) {
    #[cfg(not(target_arch = "wasm32"))]
    match arboard::Clipboard::new().and_then(|mut c| {
        c.set_text(g.room.ticket.clone())?;
        Ok(c)
    }) {
        Ok(c) => {
            g.clipboard = Some(c);
            g.copied = 2.;
        }
        Err(_) => g.room.error = "Clipboard unavailable".into(),
    }
    #[cfg(target_arch = "wasm32")]
    {
        let win = web_sys::window().unwrap();
        let url = win.location().href().unwrap_or_default();
        let link = format!("{}#{}", url.split('#').next().unwrap(), g.room.ticket);
        g.copied = 2.;
        wasm_bindgen_futures::spawn_local(async move {
            let clipboard = win.navigator().clipboard();
            if wasm_bindgen::JsValue::from(clipboard.clone()).is_undefined()
                || wasm_bindgen_futures::JsFuture::from(clipboard.write_text(&link))
                    .await
                    .is_err()
            {
                let _ = win.prompt_with_message_and_default("Copy this invite link", &link);
            }
        });
    }
}
fn join(ui: &mut Ui, g: &mut Game, x: f32, y: f32) {
    let w = (x * 2. - 24.).min(420.);
    panel(ui, rect(x, y, w, 414.));
    heading(ui, x, y - 158., "Join a table", 36.);
    name(ui, g, x, y - 90., w - 48.);
    if button(ui, rect(x, y - 30., w - 48., 44.), "Paste invite", TINT) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            g.invite = arboard::Clipboard::new()
                .and_then(|mut c| c.get_text())
                .unwrap_or_default();
        }
        #[cfg(target_arch = "wasm32")]
        if let Ok(Some(code)) = web_sys::window()
            .unwrap()
            .prompt_with_message("Paste the invite link or code")
        {
            g.invite = code;
        }
    }
    let ready = g.invite.contains('@');
    let code = g.invite.rsplit('#').next().unwrap_or_default();
    label(
        ui,
        x,
        y + 14.,
        if ready {
            format!("Table  {}…", code.chars().take(10).collect::<String>())
        } else {
            "Ask the host for an invite".into()
        },
        16.,
        MUTED,
    );
    if button(
        ui,
        rect(x, y + 80., w - 48., 54.),
        "Join table",
        if ready { GOLD } else { C::TRANSPARENT },
    ) {
        g.join_as = Some(g.room.table.players[0].name.clone());
        g.room.online(Some(g.invite.clone()));
        g.page = Page::Lobby;
    }
    if button(ui, rect(x, y + 151., w - 48., 42.), "Back", TINT) {
        g.home();
    }
}
fn dialog(ui: &mut Ui, g: &mut Game, x: f32, y: f32) {
    let w = (x * 2. - 22.).min(428.);
    let a = x - w / 2. + 18.;
    let b = x + w / 2. - 18.;
    match g.modal {
        Modal::Rules => {
            panel(ui, rect(x, y, w, 600.));
            heading(ui, x, y - 255., "House rules", 34.);
            let edit = !g.room.guest && g.room.table.round.is_none();
            let r = &mut g.room.table.rules;
            let joker = r.joker;
            for (i, (s, detail, on)) in [
                (
                    "Revolution",
                    "Four of a kind flips the order",
                    &mut r.revolution,
                ),
                ("8 clear", "Play an 8 to clear the pile", &mut r.eight),
                ("Joker", "Add the strongest single", &mut r.joker),
                (
                    "3♠ reversal",
                    "Beat Joker and clear the pile",
                    &mut r.counter,
                ),
                ("Jack back", "Jacks flip order until a clear", &mut r.jack),
                ("Tribute", "Choose cards to give on redeal", &mut r.exchange),
                ("Downfall", "President must win or be Scum", &mut r.downfall),
                (
                    "3♦ opening",
                    "Start the first round with 3♦",
                    &mut r.opening,
                ),
                ("Runs", "3+ consecutive cards in one suit", &mut r.runs),
            ]
            .into_iter()
            .enumerate()
            {
                let cy = y - 198. + i as f32 * 49.5;
                let active = i != 3 || joker;
                left(ui, a, cy - 10., s, 18., if active { IVORY } else { MUTED });
                left(
                    ui,
                    a,
                    cy + 12.,
                    if active { detail } else { "Requires Joker" },
                    14.,
                    MUTED,
                );
                let center = b - 26.;
                let res = ui.interact(
                    rect(x, cy, w - 26., 48.),
                    Id::new(("toggle", i)),
                    Sense::click(),
                );
                if res.clicked() && active && edit {
                    *on = !*on
                }
                let set = *on && active;
                ui.painter().rect_filled(
                    rect(center, cy, 50., 28.),
                    14,
                    if set { GREEN } else { TINT },
                );
                ui.painter().circle_filled(
                    pos2(center + if set { 11. } else { -11. }, cy),
                    10.,
                    if set { NAVY } else { MUTED },
                );
            }
            if button(ui, rect(x, y + 251., w - 36., 46.), "Done", GOLD) {
                g.modal = Modal::None;
                g.room.sync();
            }
        }
        Modal::Help => {
            panel(ui, rect(x, y, w, 558.));
            heading(ui, x, y - 232., "How to play", 34.);
            for (i, line) in [
                "Be first to empty your hand.",
                "Lead a single, equal ranks or a run.",
                "Runs are 3+ in one suit, like 3♠ 4♠ 5♠.",
                "Beat that with 4♥ 5♥ 6♥ or higher.",
                "3 4 5 6 7 8 9 10 J Q K A 2  Joker",
                "Match the type and number of cards.",
                "Beat the starting rank or pass.",
                "After all pass, the last player leads.",
                "First out is President. Last is Scum",
                "and leads the next round. With tribute,",
                "President chooses two to give back.",
                "Vice ranks swap one with 4+ players.",
                "Tap cards to select, then press Play.",
                "Hint selects a legal move for you.",
            ]
            .into_iter()
            .enumerate()
            {
                label(
                    ui,
                    x,
                    y - 177. + i as f32 * 27.,
                    line,
                    16.,
                    if i == 4 || i == 0 { GOLD } else { IVORY },
                );
            }
            if button(ui, rect(x, y + 228., w - 36., 47.), "Got it", GOLD) {
                g.modal = Modal::None;
            }
        }
        Modal::Leave => {
            panel(ui, rect(x, y, w, 394.));
            let half = (w - 56.) * 0.5;
            let dx = half * 0.5 + 6.;
            sound_toggle(ui, g, rect(x - dx, y - 108., half, 44.));
            let voice = if g.voice_off { "Voice off" } else { "Voice on" };
            if button(ui, rect(x + dx, y - 108., half, 44.), voice, TINT) {
                g.voice_off = !g.voice_off;
            }
            heading(ui, x, y - 159., "Table menu", 32.);
            if button(ui, rect(x, y - 47., w - 44., 45.), "How to play", TINT) {
                g.modal = Modal::Help;
            }
            if button(ui, rect(x, y + 12., w - 44., 45.), "House rules", TINT) {
                g.modal = Modal::Rules;
            }
            if button(ui, rect(x, y + 74., w - 44., 45.), "Resume", GOLD) {
                g.modal = Modal::None;
            }
            let s = if g.room.net.is_some() && !g.room.guest {
                "End game for everyone"
            } else {
                "Leave table"
            };
            if button(ui, rect(x, y + 142., w - 44., 42.), s, TINT) {
                g.home();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        Modal::Name => {
            panel(ui, rect(x, y, w, 218.));
            heading(ui, x, y - 64., "Your name", 28.);
            let entry = ui.put(
                rect(x, y - 5., w - 56., 42.),
                TextEdit::singleline(&mut g.edit)
                    .char_limit(12)
                    .font(FontId::proportional(20.)),
            );
            entry.request_focus();
            if button(ui, rect(x, y + 60., w - 44., 47.), "Done", GOLD)
                || ui.input(|i| i.key_pressed(Key::Enter))
            {
                save_name(g);
            }
        }
        _ => (),
    }
}
fn seat_title(place: usize, n: usize, narrow: bool) -> &'static str {
    match title(place, n) {
        "President" if narrow => "Pres.",
        "Vice President" if narrow => "VP",
        "Vice Scum" if narrow => "V. Scum",
        role => role,
    }
}

fn play(ui: &mut Ui, g: &mut Game, layout: &mut Layout, x: f32, y: f32) {
    let t = &g.room.table;
    let r = t.round.as_ref().unwrap();
    let me = g.room.me;
    let n = t.players.len();
    if g.round != r.number {
        g.round = r.number;
        g.finished = 0;
        g.celebration = 0.;
        g.selected.clear();
        g.before_trade.clear();
        g.receipt_time = 0.;
    }
    if !g.before_trade.is_empty() && g.before_trade != g.room.hand {
        g.received = g
            .room
            .hand
            .iter()
            .copied()
            .filter(|c| !g.before_trade.contains(c))
            .collect();
        g.receipt_time = 3.6;
        g.before_trade.clear();
        g.selected.clear();
    }
    if r.tribute > 0 && (r.turn == me || r.tribute_partner() == me) && g.before_trade.is_empty() {
        g.before_trade.clone_from(&g.room.hand);
    }
    if g.step != r.step {
        g.step = r.step;
        g.clear_time = if r.cleared { 0.84 } else { 0. };
    }
    let finished = r.finishers().len();
    if finished > g.finished {
        g.finished = finished;
        g.celebration = 1.5;
    }
    let last_out = r.finishers().last().copied();
    let my_place = r.place(me);
    if my_place.is_some() {
        g.selected.clear();
    }
    if r.over() {
        let w = (x * 2. - 24.).min(430.);
        panel(ui, rect(x, y, w, 574.));
        celebrate(ui, x, y - 239., g.celebration, true);
        crown(ui, x, y - 239., 24.);
        heading(
            ui,
            x,
            y - 187.,
            if r.places.first() == Some(&me) {
                "You won!"
            } else {
                "Round complete"
            },
            32.,
        );
        for (place, &i) in r.places.iter().enumerate() {
            let cy = y - 131. + place as f32 * 38.;
            if last_out == Some(i) && g.celebration > 0. {
                ui.painter().rect_filled(
                    rect(x, cy, w - 30., 35.),
                    8,
                    GOLD.gamma_multiply(0.18 * g.celebration),
                );
            }
            left(
                ui,
                x - w / 2. + 24.,
                cy,
                if i == me { "You" } else { &t.players[i].name },
                18.,
                if i == me { GREEN } else { IVORY },
            );
            if r.fallen == Some(i) {
                label(ui, x + w / 2. - 93., cy, "Scum  ·  Downfall", 16., RED);
            } else {
                label(ui, x + w / 2. - 93., cy, title(place, n), 17., GOLD);
            }
        }
        if g.room.guest {
            label(ui, x, y + 190., "Waiting for the host", 17., MUTED);
        } else if button(ui, rect(x, y + 190., w - 46., 53.), "Next round", GOLD) {
            g.room.deal();
        }
        if button(ui, rect(x, y + 249., w - 46., 41.), "Leave table", TINT) {
            g.home();
        }
        return;
    }
    let turn = r.turn == me;
    let trading = r.tribute > 0;
    if trading && !turn {
        g.selected.clear();
    }
    let h = y * 2.;
    let w = x * 2.;
    let compact = w < 640.;
    let scale = (h / 790.).min(1.25);
    let act_y = h - 42.;
    if button(ui, rect(47., 31., 76., 39.), "Menu", NAVY) {
        g.modal = Modal::Leave;
    }
    let my_rank = my_place.or_else(|| r.defending_place(me));
    let round_label = format!("ROUND   {}", r.number);
    if let Some(rank) = my_rank {
        ui.painter().rect_filled(rect(x, 31., 146., 48.), 17, NAVY);
        label(ui, x, 21., round_label, 14., GOLD);
        label(
            ui,
            x,
            40.,
            if my_place.is_some() {
                format!("You  ·  #{} {}", rank + 1, seat_title(rank, n, true))
            } else {
                format!("You  ·  {}", title(rank, n))
            },
            14.,
            if r.fallen == Some(me) { RED } else { IVORY },
        );
    } else {
        ui.painter().rect_filled(rect(x, 31., 144., 39.), 18, NAVY);
        label(ui, x, 31., round_label, 16., GOLD);
    }
    let order = if r.reversed() { "2 to 3" } else { "3 to 2" };
    if r.jack || r.revolution {
        label(
            ui,
            w - 53.,
            52.,
            if r.jack { "Jack back" } else { "Revolution" },
            13.,
            GOLD,
        );
    }
    label(
        ui,
        w - 53.,
        31.,
        order,
        19.,
        if r.reversed() { GOLD } else { MUTED },
    );
    // Wide screens have two wing seats and a row across the top. Narrow
    // tables spread five or more opponents over two rows.
    let wings = w > 870. && h > 690. && n >= 3;
    let across = if wings { n - 3 } else { n - 1 };
    let split = across > 4 && !wings && w < across as f32 * 125.;
    let first = if split { across.div_ceil(2) } else { across };
    let mut origin = Pose::at(x, h - 132., 50., 75., 0.);
    for j in 1..n {
        let i = (me + j) % n;
        let side = wings && (j == 1 || j == n - 1);
        let index = j.saturating_sub(if wings { 2 } else { 1 });
        let second = split && index >= first;
        let (col, total) = if second {
            (index - first, across - first)
        } else {
            (index, first)
        };
        let pod_width = if side {
            182.
        } else {
            ((w - 10.) / total.max(1) as f32).min(203.)
        };
        let px = if side {
            if j == 1 { w * 0.15 } else { w * 0.85 }
        } else {
            x + (col as f32 - (total - 1) as f32 / 2.) * pod_width
        };
        let py = if side {
            h * 0.33
        } else if split {
            if second { 151. } else { 80. }
        } else if compact {
            99.
        } else {
            110.
        };
        let p = &t.players[i];
        let count = r.counts[i];
        let active = r.turn == i;
        let winner = r.places.first() == Some(&i);
        let tint = if active { GOLD } else { NAVY };
        if count == 0 {
            let badge_y = py - if split { 19. } else { 12. };
            if last_out == Some(i) {
                celebrate(ui, px, badge_y, g.celebration, winner);
            }
            if winner {
                crown(ui, px, badge_y, if split { 11. } else { 17. });
            }
        }
        let cw = if split {
            25_f32
        } else if compact {
            39.
        } else if side {
            74.
        } else {
            54.
        }
        .min(pod_width / 2.9);
        for k in 0..count.min(7) {
            let f = k as f32 - (count.min(7) as f32 - 1.) / 2.;
            let to = Pose::at(
                px + f * cw * 0.23,
                py + f * f * 1.6,
                10. + k as f32 * 3.,
                cw,
                -f * 0.13,
            );
            layout.add(
                500 + i as u64 * 30 + k as u64,
                BACK,
                to,
                Some(Pose::at(x, y, 1., 35., 0.)),
                k as f32 * 0.04,
            );
        }
        if r.owner == i {
            origin = Pose::at(px, py, 40., cw, 0.);
        }
        let cy = py
            + if split {
                18.
            } else if side {
                54.
            } else {
                38.
            };
        ui.painter().rect_filled(
            rect(
                px,
                cy,
                (pod_width - 6.).min(182.),
                if split { 44. } else { 54. },
            ),
            14,
            tint,
        );
        // Keep both words and any duplicate-name suffix visible on phone tables.
        let size = if compact { 15. } else { 17. };
        label(
            ui,
            px,
            cy - 10.,
            &p.name,
            fitted_size(ui, &p.name, size, pod_width.min(188.) - 14.),
            if active { NAVY } else { IVORY },
        );
        // Numbered titles are locked in this round. Active players retain
        // their title from the last deal alongside the card count.
        let narrow = pod_width < 145.;
        let fallen = r.fallen == Some(i);
        let status = if fallen {
            format!("#{n}  Scum")
        } else if let Some(place) = r.place(i) {
            format!("#{}  {}", place + 1, seat_title(place, n, narrow))
        } else if let Some(rank) = r.defending_place(i) {
            let role = seat_title(rank, n, narrow);
            if r.passed[i] {
                format!("{role} · Pass")
            } else {
                format!("{role} · {count}")
            }
        } else if r.passed[i] {
            "Passed".into()
        } else {
            format!("{count} cards")
        };
        let size = if pod_width < 114. { 12. } else { 14. };
        label(
            ui,
            px,
            cy + 11.,
            status,
            size,
            if fallen {
                RED
            } else if active {
                NAVY
            } else if winner || r.defending_place(i) == Some(0) && count > 0 {
                GOLD
            } else if count == 0 {
                GREEN
            } else {
                MUTED
            },
        );
    }
    let hand = &g.room.hand;
    let rows = if w < 540. {
        hand.len().div_ceil(9).clamp(1, 3)
    } else if w < 950. {
        hand.len().div_ceil(15).max(1)
    } else {
        1
    };
    let cols = hand.len().div_ceil(rows).max(1);
    let max_height = (h - if split { 452. } else { 414. }) / (1.46 + 0.73 * (rows - 1) as f32);
    let card_w = (scale * 121.)
        .min((w - 28.) / (1. + 0.32 * (cols - 1) as f32))
        .min(max_height)
        .min(148.);
    let spread = ((w - card_w - 28.) / (cols - 1).max(1) as f32).min(card_w * 0.62);
    let row_gap = card_w * 0.73;
    let base_y = act_y - 46. - card_w * 0.74;
    if let Some(place) = my_place {
        if last_out == Some(me) {
            celebrate(ui, x, base_y, g.celebration, place == 0);
        }
        if place == 0 {
            crown(ui, x, base_y - 22., 17.);
        }
        heading(ui, x, base_y + 13., title(place, n), 25.);
    }
    let top = base_y - (rows - 1) as f32 * row_gap - card_w * 0.72;
    let prompt = top - 59.;
    let edge = if split { 199. } else { 171. };
    let middle = (prompt + edge - 31.) / 2.;
    let width = ((prompt - edge - 52.) / 1.52)
        .min(118. * scale)
        .min((w - 28.) / 3.35)
        .max(39.);
    let dealer = Pose::at(x, middle, 10., width, 0.);
    let pile = if r.cleared && g.clear_time <= 0. {
        &[][..]
    } else {
        r.pile.as_slice()
    };
    if trading {
        let recipient = r.tribute_partner();
        crown(ui, x, middle - 25., 18.);
        heading(
            ui,
            x,
            middle + 8.,
            if r.tribute == 2 {
                "President"
            } else {
                "Vice President"
            },
            25.,
        );
        label(
            ui,
            x,
            middle + 34.,
            if turn {
                format!("Give {} to {}", r.tribute, t.players[recipient].name)
            } else if me == recipient {
                format!("Your best {} will be traded", r.tribute)
            } else {
                format!("Trading with {}", t.players[recipient].name)
            },
            16.,
            GOLD,
        );
    } else if pile.is_empty() {
        let ring = (width * 0.9)
            .min(middle - edge - 5.)
            .min(prompt - middle - 44.)
            .max(30.);
        for radius in [ring, ring + 5.] {
            ui.painter().circle_stroke(
                pos2(x, middle),
                radius,
                Stroke::new(1_f32, C::from_white_alpha(36)),
            );
        }
        for sign in [-1., 1.] {
            let start = x + sign * (ring + 17.);
            let end = x + sign * (ring + 54.);
            ui.painter().line_segment(
                [pos2(start, middle), pos2(end, middle)],
                Stroke::new(1_f32, C::from_white_alpha(68)),
            );
            ui.painter().circle_filled(pos2(end, middle), 2., GOLD);
        }
        crown(ui, x, middle - 12., 22.);
        label(ui, x, middle + 27., "Open pile", 16., MUTED);
    }
    // Card IDs keep earlier plays in the scene when the next set arrives.
    // Splay the older layers and offset their edges toward the back of the table.
    let mut z = 40.;
    for (layer, set) in pile.iter().enumerate() {
        // Narrow the fan for long runs so even the end cards fit a phone.
        let gaps = set.len().saturating_sub(1) as f32;
        let spacing = if set.len() > 4 { 0.42 } else { 0.58 };
        let width = width.min((w - 24.) / (1.65 + gaps * spacing));
        let angle = 0.082_f32.min(0.25 / gaps.max(1.));
        let stagger = 0.045_f32.min(0.24 / gaps.max(1.));
        let age = (pile.len() - 1 - layer) as f32;
        let offset = age.min(6.);
        let skew = if age == 0. {
            0.
        } else if layer % 2 == 0 {
            -1.
        } else {
            1.
        };
        for (k, &c) in set.iter().enumerate() {
            let f = k as f32 - gaps / 2.;
            let p = Pose::at(
                x + (f * spacing + skew * (0.145 + offset * 0.022)) * width,
                middle + (if pile.len() > 1 { 0.048 } else { 0. } - offset * 0.032) * width,
                z,
                width,
                -angle * f + skew * (0.12 + 0.015 * offset) + 0.028,
            );
            layout.add(1000 + c as u64, c, p, Some(origin), k as f32 * stagger);
            z += 3.5;
        }
    }
    let mut cards = Vec::new();
    for (i, &c) in hand.iter().enumerate() {
        let row = i / cols;
        let count = cols.min(hand.len() - row * cols);
        let j = (i % cols) as f32 - (count as f32 - 1.) / 2.;
        let d = j / cols as f32 * 2.;
        let mut p = Pose::at(
            x + j * spread,
            base_y - (rows - 1 - row) as f32 * row_gap + d * d * card_w * 0.1,
            // Leave enough depth for a raised card to slide behind its neighbor.
            130. + i as f32 * 11.,
            card_w,
            -d * 0.09,
        );
        p.tilt = -0.22;
        if g.selected.contains(&c) {
            p.y -= card_w * 0.23;
        }
        cards.push((c, p));
    }
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let hover = pointer.and_then(|pt| {
        cards
            .iter()
            .rev()
            .find(|(_, p)| p.hits(pt.x, pt.y))
            .map(|v| v.0)
    });
    if let Some(c) = hover.filter(|_| ui.is_enabled() && (!trading || turn)) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if ui.input(|i| i.pointer.primary_clicked()) {
            if g.selected.contains(&c) {
                g.selected.retain(|&v| v != c);
            } else {
                if trading && g.selected.len() >= r.tribute {
                    g.selected.remove(0);
                } else if !trading {
                    // Allow gaps during selection so a run can be tapped in any order.
                    let same_rank = g.selected.iter().all(|a| a / 4 == c / 4);
                    let same_suit = t.rules.runs
                        && (r.top().is_empty() || is_run(r.top()))
                        && c != JOKER
                        && g.selected.iter().all(|&a| a != JOKER && a % 4 == c % 4);
                    if !same_rank && !same_suit {
                        g.selected.clear();
                    }
                }
                g.selected.push(c);
                if !trading {
                    g.selected.sort_unstable();
                }
            }
        }
    }
    for (i, (c, mut p)) in cards.into_iter().enumerate() {
        if hover == Some(c) && !g.selected.contains(&c) {
            p.y -= 7.;
        }
        if g.receipt_time > 0. && g.received.contains(&c) && !g.selected.contains(&c) {
            ui.painter()
                .circle_filled(pos2(p.x - card_w * 0.25, p.y - card_w * 0.70), 5., GREEN);
        }
        if g.selected.contains(&c) {
            ui.painter()
                .circle_filled(pos2(p.x - card_w * 0.25, p.y - card_w * 0.70), 6., NAVY);
            ui.painter()
                .circle_filled(pos2(p.x - card_w * 0.25, p.y - card_w * 0.70), 4., GOLD);
        }
        layout.add(c as u64, c, p, Some(dealer), i as f32 * 0.035);
    }
    let valid = r.check(t.rules, &g.selected);
    let can = turn && valid.is_ok() && !g.selected.is_empty();
    let message = if trading {
        if turn {
            format!("Choose tribute  ·  {} of {}", g.selected.len(), r.tribute)
        } else {
            format!("{} is choosing", t.players[r.turn].name)
        }
    } else if r.fallen == Some(me) {
        "Downfall  ·  Watching the table".to_owned()
    } else if my_place.is_some() {
        "You’re out  ·  Watching the table".to_owned()
    } else if !turn {
        format!("{}’s turn", t.players[r.turn].name)
    } else if let (false, Err(reason)) = (g.selected.is_empty(), valid) {
        reason.to_owned()
    } else if can {
        format!("Play  {}", play_label(&g.selected))
    } else if r.opening {
        "Your lead  ·  Include 3♦".to_owned()
    } else if r.top().is_empty() {
        if t.rules.runs {
            "Your lead  ·  Single, set or run".to_owned()
        } else {
            "Your lead  ·  Single or set".to_owned()
        }
    } else if r.moves(t.rules, hand).is_empty() {
        "No legal play  ·  Pass".to_owned()
    } else if is_run(r.top()) {
        let direction = if r.reversed() { "Lower" } else { "Higher" };
        format!(
            "{direction} {}-card run  ·  Beat {}",
            r.top().len(),
            game::label(r.top()[0])
        )
    } else {
        format!(
            "Your turn  ·  Beat {}{}",
            if r.top().len() > 1 {
                format!("{} × ", r.top().len())
            } else {
                String::new()
            },
            game::label(r.top()[0])
        )
    };
    ui.painter().rect_filled(
        rect(x, prompt + 2., (w - 24.).min(365.), 62.),
        19,
        C::from_rgba_unmultiplied(8, 35, 40, 215),
    );
    label(
        ui,
        x,
        prompt - 10.,
        &message,
        fitted_size(
            ui,
            &message,
            if compact { 18. } else { 21. },
            (w - 42.).min(347.),
        ),
        if turn { GOLD } else { IVORY },
    );
    let downfall = r.fallen.filter(|_| finished == 1 && g.celebration > 0.);
    let note = if let Some(seat) = downfall {
        if seat == me {
            "You are now Scum".to_owned()
        } else {
            format!("Downfall  ·  {} is now Scum", t.players[seat].name)
        }
    } else if g.receipt_time > 0. && g.selected.is_empty() && r.pile.is_empty() {
        format!(
            "Received  {}",
            g.received
                .iter()
                .map(|&c| game::label(c))
                .collect::<Vec<_>>()
                .join("  ")
        )
    } else if trading && turn {
        if g.selected.is_empty() {
            if r.tribute == 2 {
                "Any two cards, even different ranks".into()
            } else {
                "Choose any one card".into()
            }
        } else {
            g.selected
                .iter()
                .map(|&c| game::label(c))
                .collect::<Vec<_>>()
                .join("   ")
        }
    } else if trading {
        "Play starts after the exchange".into()
    } else if t.rules.downfall
        && r.step == 0
        && let Some(&president) = r.previous.first()
    {
        if president == me {
            "Downfall on  ·  Win to avoid last place".into()
        } else {
            format!("Downfall on  ·  {} must win", t.players[president].name)
        }
    } else {
        r.note.clone()
    };
    label(
        ui,
        x,
        prompt + 14.,
        &note,
        fitted_size(ui, &note, 15., (w - 42.).min(347.)),
        if downfall.is_some() { RED } else { MUTED },
    );
    let bar = (w - 22.).min(505.);
    let available = |v| if v { NAVY } else { C::TRANSPARENT };
    if button(
        ui,
        rect(x - bar * 0.372, act_y, bar * 0.25, 50.),
        "Hint",
        available(turn),
    ) {
        g.selected = r.choose(t.rules, hand, Level::Hard);
    }
    let reset = trading || (r.top().is_empty() && !g.selected.is_empty());
    let pass = button(
        ui,
        rect(x - bar * 0.098, act_y, bar * 0.25, 50.),
        if reset { "Reset" } else { "Pass" },
        available(
            turn && if reset {
                !g.selected.is_empty()
            } else {
                !r.top().is_empty()
            },
        ),
    );
    let submit = button(
        ui,
        rect(x + bar * 0.276, act_y, bar * 0.44, 50.),
        if trading { "Give cards" } else { "Play" },
        if can { GOLD } else { C::TRANSPARENT },
    );
    if ui.is_enabled() && (submit || pass || can && ui.input(|i| i.key_pressed(Key::Enter))) {
        if pass {
            g.selected.clear();
            if reset {
                return;
            }
        }
        g.room.submit(std::mem::take(&mut g.selected));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(ctx: &Context, game: &mut Game, events: Vec<Event>) -> Layout {
        let input = RawInput {
            screen_rect: Some(rect(195., 422., 390., 844.)),
            events,
            ..Default::default()
        };
        let mut layout = Layout::default();
        let _ = ctx.run(input, |ctx| {
            layout.items.clear();
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| play(ui, game, &mut layout, 195., 422.));
        });
        layout
    }
    fn tap(ctx: &Context, game: &mut Game, pos: Pos2) {
        for pressed in [true, false] {
            frame(
                ctx,
                game,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }

    #[test]
    fn tap_a_run_out_of_order_and_fit_a_full_suit_on_a_phone() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut game = Game::default();
        game.room.table.round = Some(Round {
            number: 1,
            counts: [5, 5, 5, 5, 0, 0, 0, 0],
            ..Default::default()
        });
        game.room.hand = vec![3, 7, 11, 15, 19];
        let layout = frame(&ctx, &mut game, vec![]);
        for card in [19, 3, 11, 7, 15] {
            let p = layout
                .items
                .iter()
                .find(|item| item.face == card)
                .unwrap()
                .to;
            tap(&ctx, &mut game, pos2(p.x - p.w * 0.31, p.y - p.w * 0.46));
        }
        assert_eq!(game.selected, game.room.hand);
        assert!(
            game.room
                .table
                .round
                .as_ref()
                .unwrap()
                .check(game.room.table.rules, &game.selected)
                .is_ok()
        );
        tap(&ctx, &mut game, pos2(161., 802.)); // Reset
        assert!(game.selected.is_empty());
        tap(&ctx, &mut game, pos2(55., 802.)); // Hint
        assert_eq!(game.selected, game.room.hand);

        let r = game.room.table.round.as_mut().unwrap();
        r.pile.push((0..JOKER).step_by(4).collect());
        let layout = frame(&ctx, &mut game, vec![]);
        let pile = layout
            .items
            .iter()
            .filter(|item| item.id >= 1000)
            .collect::<Vec<_>>();
        assert_eq!(pile.len(), 13);
        for item in pile {
            let p = item.to;
            assert!(p.x - 0.6 * p.w > 0. && p.x + 0.6 * p.w < 390.);
        }
    }

    // Exercise the actual portrait hit targets and buttons with a fresh deal.
    #[test]
    fn select_and_confirm_tribute_by_tapping_cards() {
        for vice in [false, true] {
            let ctx = Context::default();
            fonts(&ctx);
            let mut game = Game::default();
            game.room.table.resize(8);
            let mut places: Vec<_> = (0..8).collect();
            if vice {
                places.swap(0, 1);
            }
            game.room.table.round = Some(Round {
                number: 1,
                places,
                ..Default::default()
            });
            game.room.deal();
            if vice {
                game.room.tick(2.);
            }
            let old = game.room.hand.clone();
            let layout = frame(&ctx, &mut game, vec![]);
            let give = if vice {
                vec![old[6]]
            } else {
                vec![old[0], old[6]]
            };
            for c in &give {
                let p = layout.items.iter().find(|item| item.face == *c).unwrap().to;
                tap(&ctx, &mut game, pos2(p.x - p.w * 0.31, p.y - p.w * 0.46));
            }
            assert_eq!(game.selected, give);
            tap(&ctx, &mut game, pos2(296., 802.));
            assert!(give.iter().all(|c| !game.room.hand.contains(c)));
            assert!(game.selected.is_empty());
            assert_eq!(
                game.room.table.round.as_ref().unwrap().tribute,
                if vice { 0 } else { 1 }
            );
        }
    }
}
