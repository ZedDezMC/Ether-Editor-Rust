use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use ether_core::strings;

use crate::theme::Palette;

#[derive(Debug, Clone)]
pub struct GrowthChart {
    pub points: Vec<f64>,
    pub dates: Vec<String>,
    pub max_value: i32,
    pub accent: Color,
    pub palette: Palette,
    pub reveal_progress: f32,
    pub point_scales: [f32; 5],
}

#[derive(Debug, Default)]
pub struct ChartState {
    hovered_idx: Option<usize>,
}

impl<M> canvas::Program<M> for GrowthChart {
    type State = ChartState;

    fn update(
        &self,
        state: &mut Self::State,
        _event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        let new_hover = cursor.position_in(bounds).and_then(|pos| {
            let n = self.points.len();
            if n == 0 {
                return None;
            }
            let pad_left = 44.0_f32;
            let pad_right = 20.0_f32;
            let plot_w = (bounds.width - pad_left - pad_right).max(1.0);
            let step = if n > 1 {
                plot_w / (n - 1) as f32
            } else {
                plot_w
            };
            let rel_x = (pos.x - pad_left).clamp(0.0, plot_w);
            let idx = ((rel_x / step).round() as usize).min(n - 1);
            Some(idx)
        });

        if state.hovered_idx != new_hover {
            state.hovered_idx = new_hover;
            return Some(canvas::Action::request_redraw());
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());

        let pad_left = 44.0_f32;
        let pad_right = 20.0_f32;
        let pad_top = 20.0_f32;
        let pad_bottom = 30.0_f32;

        let plot_w = (bounds.width - pad_left - pad_right).max(1.0);
        let plot_h = (bounds.height - pad_top - pad_bottom).max(1.0);

        let data_max = self.points.iter().copied().fold(0.0_f64, f64::max);
        let max_val = (self.max_value as f64).max(data_max).max(10.0);

        // Horizontal gridlines & Y-axis labels (4 ticks)
        let grid_color = Color {
            a: 0.5,
            ..self.palette.border
        };
        for step_i in 0..=3 {
            let frac = step_i as f32 / 3.0;
            let y = pad_top + plot_h * (1.0 - frac);
            let line = Path::line(Point::new(pad_left, y), Point::new(pad_left + plot_w, y));
            frame.stroke(
                &line,
                Stroke::default().with_color(grid_color).with_width(1.0),
            );
            let tick_val = (max_val * frac as f64).round() as i32;
            frame.fill_text(Text {
                content: tick_val.to_string(),
                position: Point::new(4.0, y - 7.5),
                color: self.palette.text_secondary,
                size: 13.0.into(),
                ..Text::default()
            });
        }

        let n = self.points.len();
        if n == 0 {
            return vec![frame.into_geometry()];
        }

        let coords: Vec<Point> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let x = if n > 1 {
                    pad_left + plot_w * (i as f32 / (n - 1) as f32)
                } else {
                    pad_left + plot_w * 0.5
                };
                let norm = (val / max_val).clamp(0.0, 1.0) as f32;
                let y = pad_top + plot_h * (1.0 - norm);
                Point::new(x, y)
            })
            .collect();

        // Fixed vertical gridlines at each data point
        let v_grid_color = Color {
            a: 0.28,
            ..self.palette.border
        };
        for pt in &coords {
            let v_line = Path::line(
                Point::new(pt.x, pad_top),
                Point::new(pt.x, pad_top + plot_h),
            );
            frame.stroke(
                &v_line,
                Stroke::default().with_color(v_grid_color).with_width(1.0),
            );
        }

        // Translucent area fill & progressive path reveal
        let reveal = 1.0_f32 - (1.0_f32 - self.reveal_progress.clamp(0.0, 1.0)).powi(3);
        if coords.len() >= 2 && reveal > 0.001 {
            let total_segs = (coords.len() - 1) as f32;
            let seg_pos = (reveal * total_segs).clamp(0.0, total_segs);
            let full_segs = (seg_pos.floor() as usize).min(coords.len() - 1);
            let frac = seg_pos - full_segs as f32;

            let mut visible: Vec<Point> = coords[..=full_segs].to_vec();
            if full_segs + 1 < coords.len() && frac > 0.0001 {
                let a = coords[full_segs];
                let b = coords[full_segs + 1];
                visible.push(Point::new(
                    a.x + (b.x - a.x) * frac,
                    a.y + (b.y - a.y) * frac,
                ));
            }

            if visible.len() >= 2 {
                let baseline_y = pad_top + plot_h;
                let area = Path::new(|b| {
                    b.move_to(Point::new(visible[0].x, baseline_y));
                    for pt in &visible {
                        b.line_to(*pt);
                    }
                    b.line_to(Point::new(visible[visible.len() - 1].x, baseline_y));
                    b.close();
                });
                frame.fill(
                    &area,
                    Color {
                        a: 0.14 * reveal.clamp(0.25, 1.0),
                        ..self.accent
                    },
                );

                let line_path = Path::new(|b| {
                    b.move_to(visible[0]);
                    for pt in visible.iter().skip(1) {
                        b.line_to(*pt);
                    }
                });
                frame.stroke(
                    &line_path,
                    Stroke::default().with_color(self.accent).with_width(2.2),
                );
            }
        }

        // X-axis labels & vertices with spring pop
        for (i, pt) in coords.iter().enumerate() {
            let is_hov = state.hovered_idx == Some(i);
            let pop_scale = self
                .point_scales
                .get(i)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.0, 1.35);

            if is_hov {
                let guide = Path::line(
                    Point::new(pt.x, pad_top),
                    Point::new(pt.x, pad_top + plot_h),
                );
                frame.stroke(
                    &guide,
                    Stroke::default()
                        .with_color(Color {
                            a: 0.45,
                            ..self.accent
                        })
                        .with_width(1.0),
                );
                frame.fill(
                    &Path::circle(*pt, 10.5),
                    Color {
                        a: 0.18,
                        ..self.accent
                    },
                );
            }

            let base_r = if is_hov { 6.0 } else { 4.2 };
            let radius = base_r * pop_scale;
            if radius > 0.3 {
                frame.fill(&Path::circle(*pt, radius + 1.8), self.palette.bg_surface);
                frame.fill(&Path::circle(*pt, radius), self.accent);
            }

            if let Some(date_lbl) = self.dates.get(i) {
                let x_offset = if i == 0 {
                    0.0
                } else if i == n - 1 {
                    -34.0
                } else {
                    -17.0
                };
                frame.fill_text(Text {
                    content: date_lbl.clone(),
                    position: Point::new(pt.x + x_offset, pad_top + plot_h + 9.0),
                    color: if is_hov {
                        self.palette.text_primary
                    } else {
                        self.palette.text_secondary
                    },
                    size: 13.0.into(),
                    ..Text::default()
                });
            }
        }

        // Hover callout pill
        if let Some(idx) = state.hovered_idx {
            if let (Some(pt), Some(&val)) = (coords.get(idx), self.points.get(idx)) {
                let date_str = self.dates.get(idx).map(String::as_str).unwrap_or("");
                let cnt = (val.round() as i32).to_string();
                let label = strings::fmt(
                    strings::home::CHART_TOOLTIP,
                    &[("date", date_str), ("count", &cnt)],
                );
                let pill_w = (label.len() as f32 * 7.8).max(114.0);
                let pill_h = 26.0;
                let pill_x = (pt.x - pill_w * 0.5).clamp(pad_left, bounds.width - pill_w - 6.0);
                let pill_y = (pt.y - pill_h - 10.0).max(2.0);
                let rect = Path::rounded_rectangle(
                    Point::new(pill_x, pill_y),
                    Size::new(pill_w, pill_h),
                    6.0.into(),
                );
                frame.fill(&rect, self.palette.bg_elevated);
                frame.stroke(
                    &rect,
                    Stroke::default()
                        .with_color(self.palette.border_strong)
                        .with_width(1.0),
                );
                frame.fill_text(Text {
                    content: label,
                    position: Point::new(pill_x + 9.0, pill_y + 5.0),
                    color: self.palette.text_primary,
                    size: 13.0.into(),
                    ..Text::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}
