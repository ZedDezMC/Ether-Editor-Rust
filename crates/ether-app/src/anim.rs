use std::time::{Duration, Instant};

use iced::animation::{Animation, Easing};

/// Sub-step ceiling for semi-implicit Euler spring integration so physics stay identical
/// across 60Hz, 120Hz, 144Hz, and 240Hz displays.
const MAX_SUBSTEP: f32 = 1.0 / 240.0;

#[derive(Debug, Clone, Copy)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub epsilon: f32,
    pub vel_epsilon: f32,
}

impl SpringConfig {
    pub const MODAL_IN: Self = Self {
        stiffness: 460.0,
        damping: 32.0,
        epsilon: 0.003,
        vel_epsilon: 0.015,
    };
    pub const MODAL_OUT: Self = Self {
        stiffness: 780.0,
        damping: 56.0,
        epsilon: 0.005,
        vel_epsilon: 0.03,
    };
    pub const PANEL: Self = Self {
        stiffness: 320.0,
        damping: 30.0,
        epsilon: 0.001,
        vel_epsilon: 0.008,
    };
    pub const PILL: Self = Self {
        stiffness: 420.0,
        damping: 30.0,
        epsilon: 0.001,
        vel_epsilon: 0.008,
    };
    pub const SCREEN: Self = Self {
        stiffness: 340.0,
        damping: 32.0,
        epsilon: 0.001,
        vel_epsilon: 0.008,
    };
    pub const BOUNCY: Self = Self {
        stiffness: 460.0,
        damping: 22.0,
        epsilon: 0.001,
        vel_epsilon: 0.008,
    };
    pub const HOVER: Self = Self {
        stiffness: 500.0,
        damping: 34.0,
        epsilon: 0.001,
        vel_epsilon: 0.01,
    };
    pub const PROGRESS: Self = Self {
        stiffness: 180.0,
        damping: 26.0,
        epsilon: 0.02,
        vel_epsilon: 0.05,
    };
    /// Gentle fast critically-damped transition used in Reduced Motion mode (~100ms).
    pub const REDUCED_FADE: Self = Self {
        stiffness: 900.0,
        damping: 60.0,
        epsilon: 0.002,
        vel_epsilon: 0.02,
    };
}

/// Velocity-preserving damped harmonic spring.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub config: SpringConfig,
}

impl Spring {
    pub fn new(initial: f32, config: SpringConfig) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            config,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn set_target_with(&mut self, target: f32, config: SpringConfig) {
        self.target = target;
        self.config = config;
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn impulse(&mut self, velocity: f32) {
        self.velocity += velocity;
    }

    pub fn is_active(&self) -> bool {
        (self.value - self.target).abs() > self.config.epsilon
            || self.velocity.abs() > self.config.vel_epsilon
    }

    pub fn step(&mut self, dt: f32) {
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
            return;
        }
        let mut remaining = dt.clamp(0.0, 0.05);
        while remaining > 0.0 {
            let h = remaining.min(MAX_SUBSTEP);
            let force = -self.config.stiffness * (self.value - self.target)
                - self.config.damping * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
            remaining -= h;
        }
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
}

/// Lifecycle state machine for modals & overlays with spring enter and snappy non-bouncy exit.
#[derive(Debug, Clone, Copy)]
pub struct ModalAnim {
    pub open: bool,
    pub spring: Spring,
}

impl ModalAnim {
    pub fn new(open: bool) -> Self {
        let initial = if open { 1.0 } else { 0.0 };
        Self {
            open,
            spring: Spring::new(initial, SpringConfig::MODAL_IN),
        }
    }

    pub fn set_open(&mut self, open: bool, reduced: bool) {
        if self.open == open {
            return;
        }
        self.open = open;
        if reduced {
            self.spring
                .set_target_with(if open { 1.0 } else { 0.0 }, SpringConfig::REDUCED_FADE);
        } else if open {
            self.spring.set_target_with(1.0, SpringConfig::MODAL_IN);
        } else {
            self.spring.set_target_with(0.0, SpringConfig::MODAL_OUT);
        }
        // Advance a tiny initial step when opening from rest to avoid a blank alpha=0 frame.
        if open && self.spring.value <= 0.005 {
            self.spring.step(1.0 / 120.0);
        }
    }

    pub fn is_mounted(&self) -> bool {
        self.open || self.spring.value > 0.015 || self.spring.is_active()
    }

    pub fn is_active(&self) -> bool {
        self.spring.is_active()
    }

    pub fn step(&mut self, dt: f32) {
        self.spring.step(dt);
        if !self.open && (self.spring.value <= 0.015 || !self.spring.is_active()) {
            self.spring.snap(0.0);
        }
    }

    pub fn alpha(&self) -> f32 {
        self.spring.value.clamp(0.0, 1.0)
    }

    /// Crisp subtle scale `0.97 -> 1.0` (minimizes glyph shimmer on dense modals) or `1.0` in reduced motion.
    pub fn scale(&self, reduced: bool) -> f32 {
        if reduced {
            1.0
        } else {
            let t = self.spring.value;
            0.97 + 0.03 * t
        }
    }

    /// Vertical entrance slide `+12px -> 0` (or `-12px -> 0` for dropdowns), `0` in reduced motion.
    pub fn offset_y(&self, distance: f32, reduced: bool) -> f32 {
        if reduced {
            0.0
        } else {
            (1.0 - self.spring.value) * distance
        }
    }
}

/// Decaying 1.0 -> 0.0 highlight pulse for action feedback (Apply/Revert, Pin, Flag).
#[derive(Debug, Clone)]
pub struct FlashPulse {
    pub tag: String,
    pub positive: bool,
    pub intensity: f32,
    pub duration: f32,
}

impl FlashPulse {
    pub fn trigger(tag: impl Into<String>, positive: bool, duration: f32) -> Self {
        Self {
            tag: tag.into(),
            positive,
            intensity: 1.0,
            duration: duration.max(0.05),
        }
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.intensity = (self.intensity - dt / self.duration).max(0.0);
        self.intensity > 0.001
    }
}

/// Outcome of a single vsync tick so `EtherApp` can react to transitions (e.g., WebView2 sync).
#[derive(Debug, Clone, Copy, Default)]
pub struct TickOutcome {
    pub panels_just_settled: bool,
    pub modal_just_closed: bool,
    pub theme_crossed_midpoint: bool,
    pub notif_clear_finished: bool,
}

/// Centralized motion state for the entire application.
/// When `is_active()` is false, `window::frames()` is unsubscribed -> 0% idle CPU.
#[derive(Debug, Clone)]
pub struct MotionState {
    pub last_frame: Instant,
    pub reduced: bool,

    // Continuous indicators (only tick while corresponding flags are active)
    pub spinner_angle: f32,
    pub pulse_phase: f32,

    // Theme morph (Dark = false / 0.0, Light = true / 1.0)
    pub theme_anim: Animation<bool>,
    pub theme_icon_rot: Spring,
    theme_last_t: f32,

    // Modals & Notification panel
    pub notif: ModalAnim,
    pub toast: ModalAnim,
    pub notif_clearing: bool,
    pub notif_clear: Spring,
    pub bell_badge: Spring,
    pub bell_shake: Spring,

    pub settings: ModalAnim,
    pub palette: ModalAnim,
    pub palette_highlight: Spring,
    pub queue: ModalAnim,
    pub publish: ModalAnim,
    pub shortcuts: ModalAnim,
    pub confirm: ModalAnim,

    // Navigation & Tab pills
    pub nav_pill: Spring,
    pub screen_enter: Spring,
    pub screen_dir: f32,
    pub settings_pill: Spring,
    pub assistant_pill: Spring,
    pub lookup_pill: Spring,
    pub editor_tab_fade: Spring,
    pub tab_open_id: Option<i32>,
    pub tab_open: Spring,
    pub closing_tab: Option<(usize, String, Spring)>,

    // Translate Panels & Accordions
    pub sidebar: Spring,
    pub lookup_drawer: Spring,
    pub assistant_split: Spring,
    pub find_bar: Spring,
    pub acc_wikilinks: Spring,
    pub acc_infobox: Spring,
    pub acc_templates: Spring,
    pub acc_auto_rules: Spring,
    pub acc_refs: Spring,
    panels_were_animating: bool,
    overlays_were_mounted: bool,

    // Home stagger, hover, chart & calendar
    pub home_stagger_elapsed: f32,
    pub home_stagger_duration: f32,
    pub home_stagger_cold: bool,
    pub home_stagger_active: bool,
    pub game_hover: [Spring; 3],
    pub chart_reveal: f32,
    pub chart_reveal_active: bool,
    pub chart_points: [Spring; 5],
    pub calendar_slide: Spring,
    pub calendar_dir: f32,
    pub calendar_day_pop: Spring,

    // Action feedback micro-interactions
    pub assistant_flash: Option<FlashPulse>,
    pub lookup_flag_pop: Spring,
    pub glossary_add_pop: Spring,

    // Onboarding & Guides
    pub onb_step_enter: Spring,
    pub onb_step_dir: f32,
    pub onb_progress: Spring,
    pub onb_celebrate: Spring,
    pub onb_game_hover: [Spring; 3],
    pub credits_stagger_elapsed: f32,
    pub credits_stagger_active: bool,
    pub guide_enter: Spring,
    pub guide_lightbox: ModalAnim,
}

impl MotionState {
    pub fn new(
        is_light: bool,
        reduced: bool,
        sidebar_open: bool,
        open_wikilinks: bool,
        open_infobox: bool,
        open_templates: bool,
        open_auto_rules: bool,
        open_refs: bool,
    ) -> Self {
        let now = Instant::now();
        let theme_dur = if reduced {
            Duration::from_millis(110)
        } else {
            Duration::from_millis(280)
        };
        let theme_anim = Animation::new(is_light)
            .duration(theme_dur)
            .easing(Easing::EaseInOutCubic);

        let mut chart_points = [Spring::new(0.0, SpringConfig::BOUNCY); 5];
        if reduced {
            for p in &mut chart_points {
                p.snap(1.0);
            }
        }

        Self {
            last_frame: now,
            reduced,
            spinner_angle: 0.0,
            pulse_phase: 0.0,
            theme_anim,
            theme_icon_rot: Spring::new(0.0, SpringConfig::SCREEN),
            theme_last_t: if is_light { 1.0 } else { 0.0 },

            notif: ModalAnim::new(false),
            toast: ModalAnim::new(false),
            notif_clearing: false,
            notif_clear: Spring::new(1.0, SpringConfig::MODAL_OUT),
            bell_badge: Spring::new(1.0, SpringConfig::BOUNCY),
            bell_shake: Spring::new(0.0, SpringConfig::BOUNCY),

            settings: ModalAnim::new(false),
            palette: ModalAnim::new(false),
            palette_highlight: Spring::new(0.0, SpringConfig::PILL),
            queue: ModalAnim::new(false),
            publish: ModalAnim::new(false),
            shortcuts: ModalAnim::new(false),
            confirm: ModalAnim::new(false),

            nav_pill: Spring::new(0.0, SpringConfig::PILL),
            screen_enter: Spring::new(1.0, SpringConfig::SCREEN),
            screen_dir: 1.0,
            settings_pill: Spring::new(0.0, SpringConfig::PILL),
            assistant_pill: Spring::new(0.0, SpringConfig::PILL),
            lookup_pill: Spring::new(0.0, SpringConfig::PILL),
            editor_tab_fade: Spring::new(1.0, SpringConfig::REDUCED_FADE),
            tab_open_id: None,
            tab_open: Spring::new(1.0, SpringConfig::PANEL),
            closing_tab: None,

            sidebar: Spring::new(if sidebar_open { 1.0 } else { 0.0 }, SpringConfig::PANEL),
            lookup_drawer: Spring::new(0.0, SpringConfig::PANEL),
            assistant_split: Spring::new(0.0, SpringConfig::PANEL),
            find_bar: Spring::new(0.0, SpringConfig::PANEL),
            acc_wikilinks: Spring::new(if open_wikilinks { 1.0 } else { 0.0 }, SpringConfig::PANEL),
            acc_infobox: Spring::new(if open_infobox { 1.0 } else { 0.0 }, SpringConfig::PANEL),
            acc_templates: Spring::new(if open_templates { 1.0 } else { 0.0 }, SpringConfig::PANEL),
            acc_auto_rules: Spring::new(if open_auto_rules { 1.0 } else { 0.0 }, SpringConfig::PANEL),
            acc_refs: Spring::new(if open_refs { 1.0 } else { 0.0 }, SpringConfig::PANEL),
            panels_were_animating: false,
            overlays_were_mounted: false,

            home_stagger_elapsed: if reduced { 0.1 } else { 0.0 },
            home_stagger_duration: if reduced { 0.10 } else { 0.40 },
            home_stagger_cold: true,
            home_stagger_active: true,
            game_hover: [Spring::new(0.0, SpringConfig::HOVER); 3],
            chart_reveal: if reduced { 1.0 } else { 0.0 },
            chart_reveal_active: !reduced,
            chart_points,
            calendar_slide: Spring::new(1.0, SpringConfig::SCREEN),
            calendar_dir: 1.0,
            calendar_day_pop: Spring::new(1.0, SpringConfig::PILL),

            assistant_flash: None,
            lookup_flag_pop: Spring::new(1.0, SpringConfig::BOUNCY),
            glossary_add_pop: Spring::new(1.0, SpringConfig::BOUNCY),

            onb_step_enter: Spring::new(1.0, SpringConfig::SCREEN),
            onb_step_dir: 1.0,
            onb_progress: Spring::new(0.0, SpringConfig::PILL),
            onb_celebrate: Spring::new(1.0, SpringConfig::BOUNCY),
            onb_game_hover: [Spring::new(0.0, SpringConfig::HOVER); 3],
            credits_stagger_elapsed: 0.30,
            credits_stagger_active: false,
            guide_enter: Spring::new(1.0, SpringConfig::SCREEN),
            guide_lightbox: ModalAnim::new(false),
        }
    }

    pub fn wake(&mut self) {
        self.last_frame = Instant::now();
    }

    pub fn set_reduced(&mut self, reduced: bool) {
        self.reduced = reduced;
        let dur = if reduced {
            Duration::from_millis(110)
        } else {
            Duration::from_millis(280)
        };
        let cur = self.theme_anim.value();
        self.theme_anim = Animation::new(cur)
            .duration(dur)
            .easing(Easing::EaseInOutCubic);
        if reduced {
            self.chart_reveal = 1.0;
            self.chart_reveal_active = false;
            for p in &mut self.chart_points {
                p.snap(1.0);
            }
            for h in &mut self.game_hover {
                h.snap(h.target);
            }
            for h in &mut self.onb_game_hover {
                h.snap(h.target);
            }
            self.onb_celebrate.snap(1.0);
            self.theme_icon_rot.snap(0.0);
            self.bell_badge.snap(1.0);
            self.bell_shake.snap(0.0);
        }
    }

    pub fn trigger_theme(&mut self, to_light: bool) {
        let now = Instant::now();
        self.last_frame = now;
        let dur = if self.reduced {
            Duration::from_millis(110)
        } else {
            Duration::from_millis(280)
        };
        self.theme_anim = self.theme_anim.clone().duration(dur);
        self.theme_anim.go_mut(to_light, now);
        if !self.reduced {
            self.theme_icon_rot
                .set_target(self.theme_icon_rot.target + std::f32::consts::PI);
        }
    }

    pub fn theme_t(&self) -> f32 {
        self.theme_anim
            .interpolate(0.0_f32, 1.0_f32, self.last_frame)
            .clamp(0.0, 1.0)
    }

    pub fn trigger_screen_switch(&mut self, to_translate: bool) {
        self.wake();
        self.nav_pill.set_target_with(
            if to_translate { 1.0 } else { 0.0 },
            if self.reduced {
                SpringConfig::REDUCED_FADE
            } else {
                SpringConfig::PILL
            },
        );
        self.screen_dir = if to_translate { 1.0 } else { -1.0 };
        self.screen_enter.snap(0.0);
        self.screen_enter.set_target_with(
            1.0,
            if self.reduced {
                SpringConfig::REDUCED_FADE
            } else {
                SpringConfig::SCREEN
            },
        );
        if !to_translate {
            // Return to Home: compact stagger (<= 140ms)
            self.trigger_home_stagger(false);
        }
    }

    pub fn trigger_home_stagger(&mut self, cold_start: bool) {
        self.wake();
        self.home_stagger_cold = cold_start;
        self.home_stagger_elapsed = 0.0;
        self.home_stagger_duration = if self.reduced {
            0.10
        } else if cold_start {
            0.40
        } else {
            0.14
        };
        self.home_stagger_active = true;
    }

    pub fn trigger_chart_reveal(&mut self) {
        self.wake();
        if self.reduced {
            self.chart_reveal = 1.0;
            self.chart_reveal_active = false;
            for p in &mut self.chart_points {
                p.snap(1.0);
            }
        } else {
            self.chart_reveal = 0.0;
            self.chart_reveal_active = true;
            for p in &mut self.chart_points {
                p.snap(0.0);
            }
        }
    }

    pub fn trigger_calendar_month(&mut self, delta: i32) {
        self.wake();
        self.calendar_dir = if delta >= 0 { 1.0 } else { -1.0 };
        self.calendar_slide.snap(0.0);
        self.calendar_slide.set_target_with(
            1.0,
            if self.reduced {
                SpringConfig::REDUCED_FADE
            } else {
                SpringConfig::SCREEN
            },
        );
    }

    pub fn trigger_calendar_day(&mut self) {
        if self.reduced {
            return;
        }
        self.wake();
        self.calendar_day_pop.snap(0.88);
        self.calendar_day_pop.set_target(1.0);
    }

    pub fn trigger_bell_pop(&mut self) {
        if self.reduced {
            return;
        }
        self.wake();
        self.bell_badge.snap(1.0);
        self.bell_badge.impulse(4.8);
        self.bell_shake.snap(0.0);
        self.bell_shake.impulse(6.5);
    }

    pub fn trigger_editor_tab_fade(&mut self) {
        self.wake();
        self.editor_tab_fade.snap(0.0);
        self.editor_tab_fade
            .set_target_with(1.0, SpringConfig::REDUCED_FADE);
    }

    pub fn trigger_tab_open(&mut self, id: i32) {
        self.wake();
        self.tab_open_id = Some(id);
        if self.reduced {
            self.tab_open.snap(1.0);
        } else {
            self.tab_open.snap(0.0);
            self.tab_open.set_target_with(1.0, SpringConfig::PANEL);
        }
    }

    pub fn trigger_tab_close(&mut self, idx: usize, title: String) {
        self.wake();
        if self.reduced {
            self.closing_tab = None;
        } else {
            let mut s = Spring::new(1.0, SpringConfig::MODAL_OUT);
            s.set_target_with(0.0, SpringConfig::MODAL_OUT);
            self.closing_tab = Some((idx, title, s));
        }
    }

    pub fn trigger_assistant_flash(&mut self, key: impl Into<String>, positive: bool) {
        self.wake();
        self.assistant_flash = Some(FlashPulse::trigger(
            key,
            positive,
            if self.reduced { 0.22 } else { 0.38 },
        ));
    }

    pub fn trigger_lookup_flag_pop(&mut self) {
        if self.reduced {
            return;
        }
        self.wake();
        self.lookup_flag_pop.snap(0.0);
        self.lookup_flag_pop.set_target(1.0);
    }

    pub fn trigger_glossary_add_pop(&mut self) {
        if self.reduced {
            return;
        }
        self.wake();
        self.glossary_add_pop.snap(0.0);
        self.glossary_add_pop.set_target(1.0);
    }

    pub fn trigger_screen_enter(&mut self, dir: f32) {
        self.wake();
        self.screen_dir = if dir >= 0.0 { 1.0 } else { -1.0 };
        self.screen_enter.snap(0.0);
        self.screen_enter.set_target_with(
            1.0,
            if self.reduced {
                SpringConfig::REDUCED_FADE
            } else {
                SpringConfig::SCREEN
            },
        );
    }

    pub fn trigger_onb_step(&mut self, dir: f32, step_progress: f32) {
        self.wake();
        self.onb_step_dir = if dir >= 0.0 { 1.0 } else { -1.0 };
        self.onb_step_enter.snap(0.0);
        self.onb_step_enter.set_target_with(
            1.0,
            if self.reduced {
                SpringConfig::REDUCED_FADE
            } else {
                SpringConfig::SCREEN
            },
        );
        if self.reduced {
            self.onb_progress.snap(step_progress);
        } else {
            self.onb_progress.set_target(step_progress);
        }
    }

    pub fn trigger_onb_celebrate(&mut self) {
        if self.reduced {
            self.onb_celebrate.snap(1.0);
            return;
        }
        self.wake();
        self.onb_celebrate.snap(0.76);
        self.onb_celebrate.set_target(1.0);
        self.onb_celebrate.impulse(2.4);
    }

    pub fn trigger_guide_enter(&mut self) {
        self.wake();
        self.guide_enter.snap(0.0);
        self.guide_enter.set_target_with(
            1.0,
            if self.reduced {
                SpringConfig::REDUCED_FADE
            } else {
                SpringConfig::SCREEN
            },
        );
    }

    pub fn trigger_credits_stagger(&mut self) {
        self.wake();
        self.credits_stagger_elapsed = 0.0;
        self.credits_stagger_active = true;
    }

    pub fn credits_item_t(&self, delay_secs: f32) -> f32 {
        if !self.credits_stagger_active {
            return 1.0;
        }
        let dur = if self.reduced { 0.10 } else { 0.32 };
        if self.reduced {
            let t = (self.credits_stagger_elapsed / dur).clamp(0.0, 1.0);
            return 1.0 - (1.0 - t).powi(2);
        }
        let span = (dur - delay_secs).max(0.11);
        let raw = ((self.credits_stagger_elapsed - delay_secs) / span).clamp(0.0, 1.0);
        1.0 - (1.0 - raw).powi(3)
    }

    /// Computes normalized 0..1 eased progress for an item in Home stagger with given start delay.
    pub fn home_item_t(&self, delay_secs: f32) -> f32 {
        if !self.home_stagger_active {
            return 1.0;
        }
        if self.reduced {
            let t = (self.home_stagger_elapsed / self.home_stagger_duration.max(0.01)).clamp(0.0, 1.0);
            return 1.0 - (1.0 - t).powi(2);
        }
        let span = (self.home_stagger_duration - delay_secs).max(0.11);
        let raw = ((self.home_stagger_elapsed - delay_secs) / span).clamp(0.0, 1.0);
        // Smooth exponential ease-out
        1.0 - (1.0 - raw).powi(3)
    }

    pub fn any_translate_panel_animating(&self) -> bool {
        self.sidebar.is_active()
            || self.lookup_drawer.is_active()
            || self.assistant_split.is_active()
            || self.find_bar.is_active()
    }

    pub fn any_modal_mounted(&self) -> bool {
        self.notif.is_mounted()
            || self.palette.is_mounted()
            || self.settings.is_mounted()
            || self.shortcuts.is_mounted()
            || self.confirm.is_mounted()
            || self.queue.is_mounted()
            || self.publish.is_mounted()
    }

    /// Returns true if at least one spring, animation, stagger, pulse, or continuous loading indicator needs vsync ticks.
    pub fn is_active(&self, any_loading: bool, any_download_anim: bool) -> bool {
        any_loading
            || any_download_anim
            || self.theme_anim.is_animating(self.last_frame)
            || self.theme_icon_rot.is_active()
            || self.notif.is_active()
            || self.toast.is_active()
            || self.notif_clearing
            || self.notif_clear.is_active()
            || self.bell_badge.is_active()
            || self.bell_shake.is_active()
            || self.settings.is_active()
            || self.palette.is_active()
            || self.palette_highlight.is_active()
            || self.queue.is_active()
            || self.publish.is_active()
            || self.shortcuts.is_active()
            || self.confirm.is_active()
            || self.nav_pill.is_active()
            || self.screen_enter.is_active()
            || self.settings_pill.is_active()
            || self.assistant_pill.is_active()
            || self.lookup_pill.is_active()
            || self.editor_tab_fade.is_active()
            || self.tab_open.is_active()
            || self.closing_tab.as_ref().is_some_and(|(_, _, s)| s.is_active())
            || self.sidebar.is_active()
            || self.lookup_drawer.is_active()
            || self.assistant_split.is_active()
            || self.find_bar.is_active()
            || self.acc_wikilinks.is_active()
            || self.acc_infobox.is_active()
            || self.acc_templates.is_active()
            || self.acc_auto_rules.is_active()
            || self.acc_refs.is_active()
            || self.home_stagger_active
            || self.game_hover.iter().any(Spring::is_active)
            || self.chart_reveal_active
            || self.chart_points.iter().any(Spring::is_active)
            || self.calendar_slide.is_active()
            || self.calendar_day_pop.is_active()
            || self.assistant_flash.is_some()
            || self.lookup_flag_pop.is_active()
            || self.glossary_add_pop.is_active()
            || self.onb_step_enter.is_active()
            || self.onb_progress.is_active()
            || self.onb_celebrate.is_active()
            || self.onb_game_hover.iter().any(Spring::is_active)
            || self.credits_stagger_active
            || self.guide_enter.is_active()
            || self.guide_lightbox.is_active()
    }

    /// Advances all active springs & timelines by delta-time derived from `now`.
    pub fn tick(&mut self, now: Instant, any_loading: bool) -> TickOutcome {
        let dt = now
            .saturating_duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.0005, 0.05);
        self.last_frame = now;

        let mut outcome = TickOutcome::default();

        // Continuous loading indicators (spinner & shimmer pulse)
        if any_loading {
            if !self.reduced {
                self.spinner_angle =
                    (self.spinner_angle + dt * std::f32::consts::TAU / 0.85) % std::f32::consts::TAU;
            }
            self.pulse_phase =
                (self.pulse_phase + dt * std::f32::consts::TAU / 1.4) % std::f32::consts::TAU;
        }

        // Theme midpoint detection (for syncing highlighter & WebView2 once)
        let cur_theme_t = self.theme_t();
        if (self.theme_last_t < 0.5 && cur_theme_t >= 0.5)
            || (self.theme_last_t >= 0.5 && cur_theme_t < 0.5)
        {
            outcome.theme_crossed_midpoint = true;
        }
        self.theme_last_t = cur_theme_t;
        self.theme_icon_rot.step(dt);

        // Modals & notifications
        let was_mounted = self.overlays_were_mounted;
        self.notif.step(dt);
        self.toast.step(dt);
        if self.notif_clearing {
            self.notif_clear.step(dt);
            if !self.notif_clear.is_active() && self.notif_clear.value <= 0.01 {
                self.notif_clearing = false;
                self.notif_clear.snap(1.0);
                outcome.notif_clear_finished = true;
            }
        }
        self.bell_badge.step(dt);
        self.bell_shake.step(dt);

        self.settings.step(dt);
        self.palette.step(dt);
        self.palette_highlight.step(dt);
        self.queue.step(dt);
        self.publish.step(dt);
        self.shortcuts.step(dt);
        self.confirm.step(dt);

        let now_mounted = self.any_modal_mounted();
        if was_mounted && !now_mounted {
            outcome.modal_just_closed = true;
        }
        self.overlays_were_mounted = now_mounted;

        // Navigation & Tabs
        self.nav_pill.step(dt);
        self.screen_enter.step(dt);
        self.settings_pill.step(dt);
        self.assistant_pill.step(dt);
        self.lookup_pill.step(dt);
        self.editor_tab_fade.step(dt);
        self.tab_open.step(dt);
        if !self.tab_open.is_active() {
            self.tab_open_id = None;
        }
        if let Some((_, _, ref mut s)) = self.closing_tab {
            s.step(dt);
            if !s.is_active() && s.value <= 0.01 {
                self.closing_tab = None;
            }
        }

        // Panels & Accordions
        let was_panels = self.panels_were_animating;
        self.sidebar.step(dt);
        self.lookup_drawer.step(dt);
        self.assistant_split.step(dt);
        self.find_bar.step(dt);
        self.acc_wikilinks.step(dt);
        self.acc_infobox.step(dt);
        self.acc_templates.step(dt);
        self.acc_auto_rules.step(dt);
        self.acc_refs.step(dt);

        let now_panels = self.any_translate_panel_animating();
        if was_panels && !now_panels {
            outcome.panels_just_settled = true;
        }
        self.panels_were_animating = now_panels;

        // Home stagger
        if self.home_stagger_active {
            self.home_stagger_elapsed += dt;
            if self.home_stagger_elapsed >= self.home_stagger_duration {
                self.home_stagger_elapsed = self.home_stagger_duration;
                self.home_stagger_active = false;
            }
        }

        // Hover springs
        for h in &mut self.game_hover {
            h.step(dt);
        }

        // Growth chart path reveal + sequential vertex spring pops
        if self.chart_reveal_active {
            self.chart_reveal = (self.chart_reveal + dt / 0.55).min(1.0);
            let eased = 1.0 - (1.0 - self.chart_reveal).powi(3);
            let n = self.chart_points.len();
            for (i, pt) in self.chart_points.iter_mut().enumerate() {
                let threshold = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    0.0
                };
                if eased + 0.02 >= threshold && pt.target < 0.5 {
                    pt.set_target(1.0);
                }
            }
            if self.chart_reveal >= 1.0 {
                self.chart_reveal_active = false;
                for pt in &mut self.chart_points {
                    pt.set_target(1.0);
                }
            }
        }
        for pt in &mut self.chart_points {
            pt.step(dt);
        }

        // Calendar
        self.calendar_slide.step(dt);
        self.calendar_day_pop.step(dt);

        // Action micro-feedback
        if let Some(ref mut flash) = self.assistant_flash {
            if !flash.step(dt) {
                self.assistant_flash = None;
            }
        }
        self.lookup_flag_pop.step(dt);
        self.glossary_add_pop.step(dt);

        // Onboarding & Guides
        self.onb_step_enter.step(dt);
        self.onb_progress.step(dt);
        self.onb_celebrate.step(dt);
        for h in &mut self.onb_game_hover {
            h.step(dt);
        }
        if self.credits_stagger_active {
            let dur = if self.reduced { 0.10 } else { 0.32 };
            self.credits_stagger_elapsed += dt;
            if self.credits_stagger_elapsed >= dur {
                self.credits_stagger_elapsed = dur;
                self.credits_stagger_active = false;
            }
        }
        self.guide_enter.step(dt);
        self.guide_lightbox.step(dt);

        outcome
    }

    pub fn pulse_alpha(&self) -> f32 {
        0.55 + 0.20 * self.pulse_phase.sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_and_sleeps() {
        let mut s = Spring::new(0.0, SpringConfig::MODAL_IN);
        s.set_target(1.0);
        assert!(s.is_active());
        for _ in 0..120 {
            s.step(1.0 / 60.0);
        }
        assert!(!s.is_active());
        assert!((s.value - 1.0).abs() < 1e-4);
        assert_eq!(s.velocity, 0.0);
    }

    #[test]
    fn spring_preserves_velocity_on_midflight_interrupt() {
        let mut s = Spring::new(0.0, SpringConfig::PANEL);
        s.set_target(1.0);
        for _ in 0..5 {
            s.step(1.0 / 60.0);
        }
        let vel_before = s.velocity;
        assert!(vel_before > 0.5);
        s.set_target(0.0);
        assert_eq!(s.velocity, vel_before);
        for _ in 0..120 {
            s.step(1.0 / 60.0);
        }
        assert!(!s.is_active());
        assert!((s.value - 0.0).abs() < 1e-4);
    }

    #[test]
    fn modal_anim_mounts_during_exit_and_unmounts_when_settled() {
        let mut m = ModalAnim::new(false);
        assert!(!m.is_mounted());
        m.set_open(true, false);
        assert!(m.is_mounted());
        for _ in 0..60 {
            m.step(1.0 / 60.0);
        }
        assert!((m.alpha() - 1.0).abs() < 0.01);

        m.set_open(false, false);
        m.step(1.0 / 60.0);
        assert!(m.is_mounted()); // still animating exit
        for _ in 0..60 {
            m.step(1.0 / 60.0);
        }
        assert!(!m.is_mounted());
        assert_eq!(m.alpha(), 0.0);
    }

    #[test]
    fn reduced_motion_disables_scale_and_offset() {
        let mut m = ModalAnim::new(false);
        m.set_open(true, true);
        m.step(0.03);
        assert_eq!(m.scale(true), 1.0);
        assert_eq!(m.offset_y(12.0, true), 0.0);
    }
}
