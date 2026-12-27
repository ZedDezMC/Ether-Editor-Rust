use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Renderer as _, Shell};
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{container, stack};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Transformation, Vector};

use crate::theme::Palette;

/// GPU-accelerated transform & smooth-push clip wrapper widget for Iced 0.14.
///
/// Supports:
/// - `offset(x, y)`: GPU translation without triggering sibling layout shifts.
/// - `scale(s)`: center-anchored GPU scale (`0.94 -> 1.0`, hover zoom, bounce pop).
/// - `clip(true)`: clips child drawing to own bounds via `renderer.with_layer`.
/// - `override_width(w)` / `override_height(h)`: reports animated outer size to parent while
///   laying out the child at its full target size (`inner_width` / `inner_height`) so panel text
///   never squishes or re-wraps during slide open/close.
pub struct MotionBox<'a, Message> {
    content: Element<'a, Message>,
    offset: Vector,
    scale: f32,
    clip: bool,
    override_width: Option<f32>,
    override_height: Option<f32>,
    inner_width: Option<f32>,
    inner_height: Option<f32>,
}

impl<'a, Message> MotionBox<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>) -> Self {
        Self {
            content: content.into(),
            offset: Vector::ZERO,
            scale: 1.0,
            clip: false,
            override_width: None,
            override_height: None,
            inner_width: None,
            inner_height: None,
        }
    }

    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = Vector::new(x, y);
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.01);
        self
    }

    pub fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }

    /// Smooth-Push horizontal drawer: parent sees `visible_w`, child lays out at fixed `full_w` and clips cleanly.
    pub fn push_width(mut self, visible_w: f32, full_w: f32) -> Self {
        self.override_width = Some(visible_w.max(0.0));
        self.inner_width = Some(full_w.max(1.0));
        self.clip = true;
        self
    }

    /// Smooth-Push vertical panel/bar: parent sees `visible_h`, child lays out at fixed `full_h` and clips cleanly.
    pub fn push_height(mut self, visible_h: f32, full_h: f32) -> Self {
        self.override_height = Some(visible_h.max(0.0));
        self.inner_height = Some(full_h.max(1.0));
        self.clip = true;
        self
    }

    fn compute_transform(&self, bounds: Rectangle) -> Option<Transformation> {
        let has_offset = self.offset.x.abs() > 0.01 || self.offset.y.abs() > 0.01;
        let has_scale = (self.scale - 1.0).abs() > 0.0005;
        if !has_offset && !has_scale {
            return None;
        }
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        let t = if has_scale {
            Transformation::translate(cx + self.offset.x, cy + self.offset.y)
                * Transformation::scale(self.scale)
                * Transformation::translate(-cx, -cy)
        } else {
            Transformation::translate(self.offset.x, self.offset.y)
        };
        Some(t)
    }

    fn map_cursor(&self, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Cursor {
        if self.clip {
            if let Some(pos) = cursor.position() {
                if !bounds.contains(pos) {
                    return mouse::Cursor::Unavailable;
                }
            }
        }
        let Some(t) = self.compute_transform(bounds) else {
            return cursor;
        };
        let inv = t.inverse();
        match cursor {
            mouse::Cursor::Available(p) => mouse::Cursor::Available(p * inv),
            mouse::Cursor::Levitating(p) => mouse::Cursor::Levitating(p * inv),
            mouse::Cursor::Unavailable => mouse::Cursor::Unavailable,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for MotionBox<'_, Message> {
    fn size(&self) -> Size<Length> {
        let mut s = self.content.as_widget().size();
        if let Some(w) = self.override_width {
            s.width = Length::Fixed(w);
        }
        if let Some(h) = self.override_height {
            s.height = Length::Fixed(h);
        }
        s
    }

    fn size_hint(&self) -> Size<Length> {
        let mut s = self.content.as_widget().size_hint();
        if let Some(w) = self.override_width {
            s.width = Length::Fixed(w);
        }
        if let Some(h) = self.override_height {
            s.height = Length::Fixed(h);
        }
        s
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let mut child_limits = *limits;
        if let Some(w) = self.inner_width {
            child_limits = child_limits.width(Length::Fixed(w));
        }
        if let Some(h) = self.inner_height {
            child_limits = child_limits.height(Length::Fixed(h));
        }

        let child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let child_size = child_node.size();

        let outer_w = self.override_width.unwrap_or(child_size.width);
        let outer_h = self.override_height.unwrap_or(child_size.height);
        let resolved = limits.resolve(Length::Fixed(outer_w), Length::Fixed(outer_h), Size::new(outer_w, outer_h));

        layout::Node::with_children(resolved, vec![child_node])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 0.5 || bounds.height < 0.5 {
            return;
        }
        let Some(child_layout) = layout.children().next() else {
            return;
        };
        let mapped_cursor = self.map_cursor(bounds, cursor);
        let transform = self.compute_transform(bounds);

        let draw_child = |r: &mut Renderer, vp: &Rectangle| {
            if let Some(t) = transform {
                r.with_transformation(t, |r2| {
                    self.content.as_widget().draw(
                        &tree.children[0],
                        r2,
                        theme,
                        style,
                        child_layout,
                        mapped_cursor,
                        vp,
                    );
                });
            } else {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    child_layout,
                    mapped_cursor,
                    vp,
                );
            }
        };

        if self.clip {
            let clip_rect = bounds.intersection(viewport).unwrap_or(Rectangle::with_size(Size::ZERO));
            if clip_rect.width > 0.5 && clip_rect.height > 0.5 {
                renderer.with_layer(clip_rect, |r| {
                    draw_child(r, &clip_rect);
                });
            }
        } else {
            draw_child(renderer, viewport);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], child_layout, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            let mapped = self.map_cursor(layout.bounds(), cursor);
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                mapped,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if let Some(child_layout) = layout.children().next() {
            let mapped = self.map_cursor(layout.bounds(), cursor);
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                mapped,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        let bounds = layout.bounds();
        let child_layout = layout.children().next()?;
        let mut extra = self.offset;
        if (self.scale - 1.0).abs() > 0.0005 {
            let cx = bounds.x + bounds.width * 0.5;
            let cy = bounds.y + bounds.height * 0.5;
            let child_origin = child_layout.position();
            extra.x += (child_origin.x - cx) * (self.scale - 1.0);
            extra.y += (child_origin.y - cy) * (self.scale - 1.0);
        }
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            child_layout,
            renderer,
            viewport,
            translation + extra,
        )
    }
}

impl<'a, Message: 'a> From<MotionBox<'a, Message>> for Element<'a, Message> {
    fn from(m: MotionBox<'a, Message>) -> Self {
        Self::new(m)
    }
}

/// GPU-smooth spring-animated sliding pill background track for segmented tabs.
/// Place underneath an equal-portion `row!` of transparent tab buttons via `sliding_pill_track`.
#[derive(Debug, Clone)]
struct SlidingPillCanvas {
    count: usize,
    pos: f32,
    fill: Color,
    border: Color,
    radius: f32,
    inset: f32,
}

impl<M> canvas::Program<M> for SlidingPillCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        if self.count == 0 || bounds.width <= 2.0 || bounds.height <= 2.0 {
            return vec![frame.into_geometry()];
        }
        let seg_w = bounds.width / self.count as f32;
        let x = (self.pos * seg_w + self.inset).clamp(0.0, (bounds.width - seg_w + self.inset).max(0.0));
        let w = (seg_w - self.inset * 2.0).max(4.0);
        let h = (bounds.height - self.inset * 2.0).max(4.0);
        let rect = Path::rounded_rectangle(
            Point::new(x, self.inset),
            Size::new(w, h),
            self.radius.into(),
        );
        frame.fill(&rect, self.fill);
        frame.stroke(
            &rect,
            Stroke::default().with_color(self.border).with_width(1.0),
        );
        vec![frame.into_geometry()]
    }
}

/// Wraps an equal-segment tab row with a spring-animated sliding pill indicator behind it.
pub fn sliding_pill_bar<'a, Message: 'a>(
    p: Palette,
    count: usize,
    pill_pos: f32,
    radius: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let track = canvas::Canvas::new(SlidingPillCanvas {
        count,
        pos: pill_pos,
        fill: p.accent_soft,
        border: Color {
            a: (p.accent.a * 0.45).clamp(0.0, 1.0),
            ..p.accent
        },
        radius,
        inset: 2.0,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    container(stack![track, content.into()])
        .style(move |_| container::Style {
            background: Some(p.bg_elevated.into()),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: (radius + 2.0).into(),
            },
            ..Default::default()
        })
        .into()
}

/// Vertical spring-animated selection highlight track for Command Palette rows.
#[derive(Debug, Clone)]
struct VerticalHighlightCanvas {
    row_index: f32,
    row_height: f32,
    row_gap: f32,
    fill: Color,
    border: Color,
}

impl<M> canvas::Program<M> for VerticalHighlightCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let y = self.row_index * (self.row_height + self.row_gap);
        if y + self.row_height < 0.0 || y > bounds.height || bounds.width <= 4.0 {
            return vec![frame.into_geometry()];
        }
        let rect = Path::rounded_rectangle(
            Point::new(0.0, y),
            Size::new(bounds.width, self.row_height),
            8.0.into(),
        );
        frame.fill(&rect, self.fill);
        frame.stroke(
            &rect,
            Stroke::default().with_color(self.border).with_width(1.0),
        );
        vec![frame.into_geometry()]
    }
}

pub fn vertical_highlight_track<'a, Message: 'a>(
    p: Palette,
    row_index: f32,
    row_height: f32,
    row_gap: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let track = canvas::Canvas::new(VerticalHighlightCanvas {
        row_index,
        row_height,
        row_gap,
        fill: p.bg_active,
        border: Color {
            a: (p.accent.a * 0.45).clamp(0.0, 1.0),
            ..p.accent
        },
    })
    .width(Length::Fill)
    .height(Length::Fill);

    stack![track, content.into()].into()
}

/// Lightweight GPU-drawn rotating loading spinner arc (uses `angle` from `MotionState`, or
/// soft pulsing dot in Reduced Motion mode).
#[derive(Debug, Clone)]
struct SpinnerCanvas {
    angle: f32,
    color: Color,
    reduced: bool,
    pulse: f32,
}

impl<M> canvas::Program<M> for SpinnerCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let r = (bounds.width.min(bounds.height) * 0.5 - 2.0).max(2.0);

        if self.reduced {
            let dot = Path::circle(center, r * 0.55);
            frame.fill(
                &dot,
                Color {
                    a: self.color.a * self.pulse.clamp(0.25, 1.0),
                    ..self.color
                },
            );
            return vec![frame.into_geometry()];
        }

        // Faint track ring
        let track = Path::circle(center, r);
        frame.stroke(
            &track,
            Stroke::default()
                .with_color(Color {
                    a: self.color.a * 0.22,
                    ..self.color
                })
                .with_width(2.0),
        );

        // Rotating 250-degree arc
        let arc = Path::new(|b| {
            let steps = 20;
            let sweep = std::f32::consts::PI * 1.35;
            for i in 0..=steps {
                let a = self.angle + sweep * (i as f32 / steps as f32);
                let pt = Point::new(center.x + r * a.cos(), center.y + r * a.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
        });
        frame.stroke(
            &arc,
            Stroke::default()
                .with_color(self.color)
                .with_width(2.0)
                .with_line_cap(canvas::LineCap::Round),
        );
        vec![frame.into_geometry()]
    }
}

pub fn spinner<'a, Message: 'a>(
    size: f32,
    color: Color,
    angle: f32,
    reduced: bool,
    pulse: f32,
) -> Element<'a, Message> {
    canvas::Canvas::new(SpinnerCanvas {
        angle,
        color,
        reduced,
        pulse,
    })
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .into()
}
