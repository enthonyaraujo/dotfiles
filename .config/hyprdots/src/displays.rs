use super::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
impl Rect {
    fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn overlaps(self, r: Self) -> bool {
        self.x < r.x + r.w && r.x < self.x + self.w && self.y < r.y + r.h && r.y < self.y + self.h
    }
    fn near(self, other: Self) -> [Self; 4] {
        let x = self.x.clamp(other.x - self.w + 1., other.x + other.w - 1.);
        let y = self.y.clamp(other.y - self.h + 1., other.y + other.h - 1.);
        let align = |v: f64, a: f64, b: f64| {
            if (v - a).abs() < 90. {
                a
            } else if (v - b).abs() < 90. {
                b
            } else {
                v.round()
            }
        };
        let x = align(x, other.x, other.x + other.w - self.w);
        let y = align(y, other.y, other.y + other.h - self.h);
        [
            Self {
                x: other.x - self.w,
                y,
                ..self
            },
            Self {
                x: other.x + other.w,
                y,
                ..self
            },
            Self {
                x,
                y: other.y - self.h,
                ..self
            },
            Self {
                x,
                y: other.y + other.h,
                ..self
            },
        ]
    }
}
fn snap(rects: &[Rect], index: usize, drag: Rect) -> Option<Rect> {
    let others = rects
        .iter()
        .enumerate()
        .filter_map(|(i, r)| (i != index).then_some(*r))
        .collect::<Vec<_>>();
    others
        .iter()
        .flat_map(|r| drag.near(*r))
        .filter(|c| !others.iter().any(|r| r.overlaps(*c)))
        .min_by_key(|c| (c.x - drag.x).hypot(c.y - drag.y).round() as i64)
}
fn logical(m: &V) -> Rect {
    let scale = m["scale"].as_f64().unwrap_or(1.);
    let size = |k: &str| (m[k].as_f64().unwrap_or_default() / scale).round();
    let (mut w, mut h) = (size("width"), size("height"));
    if m["transform"].as_u64().unwrap_or_default() % 2 == 1 {
        std::mem::swap(&mut w, &mut h)
    }
    Rect {
        x: m["x"].as_f64().unwrap_or_default(),
        y: m["y"].as_f64().unwrap_or_default(),
        w,
        h,
    }
}
fn transform(rects: &[Rect], width: i32, height: i32) -> (f64, f64, f64) {
    let mut bounds = rects[0];
    for r in rects {
        let right = (bounds.x + bounds.w).max(r.x + r.w);
        let bottom = (bounds.y + bounds.h).max(r.y + r.h);
        bounds.x = bounds.x.min(r.x);
        bounds.y = bounds.y.min(r.y);
        bounds.w = right - bounds.x;
        bounds.h = bottom - bounds.y;
    }
    let (w, h) = (width as f64, height as f64);
    let s = ((w - 44.) / bounds.w).min((h - 48.) / bounds.h);
    (
        s,
        (w - bounds.w * s) / 2. - bounds.x * s,
        (h - bounds.h * s) / 2. - bounds.y * s,
    )
}

pub fn map(w: &Win, page: &adw::PreferencesPage, monitors: &V) {
    let data = Rc::new(list(monitors).to_vec());
    if data.len() < 2 {
        return;
    }
    let rects = Rc::new(data.iter().map(logical).collect::<Vec<_>>());
    let g = group(
        page,
        "Arrange displays",
        "Drag a display to an edge of another display. Release to test the layout for 15 seconds.",
    );
    let area = gtk::DrawingArea::builder()
        .content_height(240)
        .hexpand(true)
        .build();
    area.add_css_class("card");
    area.set_cursor_from_name(Some("grab"));
    let drag = Rc::new(Cell::new(None::<(usize, Rect)>));
    let state = drag.clone();
    let layout = rects.clone();
    let screens = data.clone();
    area.set_draw_func(move |a, cr, width, height| {
        let mut bounds = layout.to_vec();
        if let Some((_, moving)) = state.get() {
            bounds.push(moving);
        }
        let (s, ox, oy) = transform(&bounds, width, height);
        let paint = |i: usize, r: Rect, moving: bool| {
            let x = ox + r.x * s + 3.;
            let y = oy + r.y * s + 3.;
            let width = (r.w * s - 6.).max(1.);
            let height = (r.h * s - 6.).max(1.);
            let c = a.color();
            let color = |alpha| {
                cr.set_source_rgba(c.red().into(), c.green().into(), c.blue().into(), alpha)
            };
            let _ = cr.save();
            cr.rectangle(x, y, width, height);
            color(if moving { 0.38 } else { 0.10 });
            let _ = cr.fill_preserve();
            color(0.65);
            cr.set_line_width(2.);
            let _ = cr.stroke();
            cr.rectangle(x, y, width, height);
            cr.clip();
            color(1.);
            for (label, size, offset) in [
                ((i + 1).to_string(), 24., -2.),
                (text(&screens[i]["name"]).to_owned(), 12., 16.),
            ] {
                cr.set_font_size(size);
                if let Ok(ext) = cr.text_extents(&label) {
                    cr.move_to(x + (width - ext.width()) / 2., y + height / 2. + offset);
                    let _ = cr.show_text(&label);
                }
            }
            let _ = cr.restore();
        };
        for (i, r) in layout.iter().enumerate() {
            if state.get().is_none_or(|(j, _)| i != j) {
                paint(i, *r, false)
            }
        }
        if let Some((i, r)) = state.get() {
            paint(i, r, true)
        }
    });
    let gesture = gtk::GestureDrag::new();
    let layout = rects.clone();
    let state = drag.clone();
    gesture.connect_drag_begin(move |d, x, y| {
        let Some(a) = d.widget() else { return };
        let (s, ox, oy) = transform(&layout, a.width(), a.height());
        if let Some(i) = layout
            .iter()
            .position(|r| r.contains((x - ox) / s, (y - oy) / s))
        {
            state.set(Some((i, layout[i])));
            a.set_cursor_from_name(Some("grabbing"));
            a.queue_draw();
        }
    });
    let layout = rects.clone();
    let state = drag.clone();
    gesture.connect_drag_update(move |d, dx, dy| {
        if let (Some(a), Some((i, _))) = (d.widget(), state.get()) {
            let (s, _, _) = transform(&layout, a.width(), a.height());
            let r = layout[i];
            state.set(Some((
                i,
                Rect {
                    x: r.x + dx / s,
                    y: r.y + dy / s,
                    ..r
                },
            )));
            a.queue_draw();
        }
    });
    let weak = w.downgrade();
    gesture.connect_drag_end(move |d, dx, dy| {
        if let Some(a) = d.widget() {
            a.set_cursor_from_name(Some("grab"));
            a.queue_draw()
        }
        let Some((i, r)) = drag.take() else { return };
        if dx.hypot(dy) < 6. {
            return;
        }
        let Some(candidate) = snap(&rects, i, r) else {
            return;
        };
        if candidate == rects[i] {
            return;
        }
        if let Some(w) = weak.upgrade() {
            report((|| {
                let m = &data[i];
                let output = text(&m["name"]);
                let live = query("monitors")?;
                ensure!(
                    list(&live).len() == data.len()
                        && data.iter().all(|old| list(&live)
                            .iter()
                            .any(|n| n["name"] == old["name"] && logical(n) == logical(old))),
                    "Displays changed. Refresh the layout."
                );
                let spec = format!(
                    "{}x{}@{:.2},{}x{},{}",
                    m["width"],
                    m["height"],
                    m["refreshRate"].as_f64().context("Refresh rate")?,
                    candidate.x,
                    candidate.y,
                    m["scale"]
                );
                config::preview(&w, output, spec)
            })())
        }
    });
    area.add_controller(gesture);
    g.add(&area);
}

pub fn popup(w: &Win) -> Result<()> {
    w.set_default_size(650, 620);
    let view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new("Displays", "")));
    view.add_top_bar(&header);
    let page = adw::PreferencesPage::new();
    view.set_content(Some(&page));
    w.set_content(Some(&view));
    settings::displays(w, &page)
}

#[test]
fn edges() {
    let a = Rect {
        x: 0.,
        y: 0.,
        w: 1536.,
        h: 864.,
    };
    let b = Rect {
        x: 1536.,
        y: 0.,
        w: 1920.,
        h: 1080.,
    };
    for (x, y) in [(-1920., 0.), (1536., 0.), (0., -1080.), (0., 864.)] {
        let moved = snap(
            &[a, b],
            1,
            Rect {
                x: x + 10.,
                y: y + 5.,
                ..b
            },
        )
        .unwrap();
        assert_eq!((moved.x, moved.y), (x, y));
        assert!(!a.overlaps(moved));
    }
    assert_eq!(
        logical(&json!({"width":1920,"height":1080,"scale":1.25})),
        a
    );
}
