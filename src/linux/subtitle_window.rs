//! The caption window on the desktop. An X11 window that no window manager places stays
//! above a game in full screen, on Wayland desktops too, where XWayland shows it.
use super::picture;
use crate::{
    captions::{Row, TextRenderer},
    platform,
};
use eframe::egui::{Rect, pos2, vec2};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use x11rb::{
    connection::{Connection, RequestConnection},
    errors::ReplyOrIdError,
    protocol::{
        Event,
        shape::{self, ConnectionExt as _},
        xproto::*,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

/// Position and size in pixels.
type Area = [i32; 4];
struct Drag {
    /// The edges that follow the pointer: left, right, top, bottom. None moves the window.
    edges: [bool; 4],
    from: (i32, i32),
    area: Area,
}
pub(super) struct CaptionWindow {
    conn: RustConnection,
    window: Window,
    gc: Gcontext,
    cursor_font: Font,
    scale: f32,
    area: Cell<Area>,
    drag: RefCell<Option<Drag>>,
    clicked: Cell<Option<Instant>>,
    finished: Cell<bool>,
    last: Option<(Vec<Row>, i32, i32, i32, bool)>,
    renderer: TextRenderer,
}
pub(super) fn pump_messages() {}
pub(super) fn end_move(_: &std::thread::JoinHandle<()>) {}

fn pixels(bounds: Rect, scale: f32) -> Area {
    [bounds.left(), bounds.top(), bounds.width(), bounds.height()]
        .map(|v| (v * scale).round() as i32)
}
fn edges([x, y, w, h]: Area, (px, py): (i32, i32), scale: f32) -> [bool; 4] {
    let edge = (12. * scale).max(6.) as i32;
    [
        px < x + edge,
        px >= x + w - edge,
        py < y + edge,
        py >= y + h - edge,
    ]
}
/// Where the window goes when the pointer does. It never gets too small for a caption.
fn dragged(drag: &Drag, (px, py): (i32, i32), scale: f32) -> Area {
    let [x, y, w, h] = drag.area;
    let (dx, dy) = (px - drag.from.0, py - drag.from.1);
    let [left, right, top, bottom] = drag.edges;
    if !drag.edges.contains(&true) {
        return [x + dx, y + dy, w, h];
    }
    let least = [420., 84.].map(|v| (v * scale) as i32);
    let (x, w) = side(x, w, dx, left, right, least[0]);
    let (y, h) = side(y, h, dy, top, bottom, least[1]);
    [x, y, w, h]
}
/// One axis of a resize: the start or the end of it follows the pointer.
fn side(at: i32, size: i32, by: i32, start: bool, end: bool, least: i32) -> (i32, i32) {
    if start {
        let new = (size - by).max(least);
        (at + size - new, new)
    } else if end {
        (at, (size + by).max(least))
    } else {
        (at, size)
    }
}

impl CaptionWindow {
    pub fn new(bounds: Rect) -> Option<Self> {
        Self::open(bounds)
            .inspect_err(|e| crate::journal::note(format!("no caption window: {e:#}")))
            .ok()
    }
    fn open(bounds: Rect) -> anyhow::Result<Self> {
        let (conn, screen) = RustConnection::connect(None)?;
        let screen = conn.setup().roots[screen].clone();
        // Colours with their own transparency.
        let visual = screen
            .allowed_depths
            .iter()
            .filter(|depth| depth.depth == 32)
            .flat_map(|depth| &depth.visuals)
            .find(|visual| visual.class == VisualClass::TRUE_COLOR && visual.red_mask == 0xff0000)
            .ok_or_else(|| anyhow::anyhow!("The display has no transparent windows"))?
            .visual_id;
        conn.extension_information(shape::X11_EXTENSION_NAME)?
            .ok_or_else(|| anyhow::anyhow!("The display has no window shapes"))?;
        let scale = platform::scale(&conn);
        let area = pixels(bounds, scale);
        let (window, gc, colormap, cursor_font) = (
            conn.generate_id()?,
            conn.generate_id()?,
            conn.generate_id()?,
            conn.generate_id()?,
        );
        conn.create_colormap(ColormapAlloc::NONE, colormap, screen.root, visual)?;
        let attributes = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .override_redirect(1)
            .colormap(colormap)
            .event_mask(
                EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            );
        conn.create_window(
            32,
            window,
            screen.root,
            area[0] as i16,
            area[1] as i16,
            area[2].max(1) as u16,
            area[3].max(1) as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &attributes,
        )?
        .check()?;
        conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"VRCLT Captions",
        )?;
        conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"vrclt-captions\0VRCLT\0",
        )?;
        conn.create_gc(gc, window, &CreateGCAux::new())?;
        conn.open_font(cursor_font, b"cursor")?;
        conn.flush()?;
        Ok(Self {
            conn,
            window,
            gc,
            cursor_font,
            scale,
            area: Cell::new(area),
            drag: RefCell::default(),
            clicked: Cell::default(),
            finished: Cell::default(),
            last: None,
            renderer: TextRenderer::default(),
        })
    }
    pub fn bounds(&self) -> Option<Rect> {
        let _ = self.handle_events();
        let [x, y, w, h] = self.area.get().map(|v| v as f32 / self.scale);
        Some(Rect::from_min_size(pos2(x, y), vec2(w, h)))
    }
    pub fn set_bounds(&self, bounds: Rect) {
        let _ = self.place(pixels(bounds, self.scale));
    }
    pub fn finished_edit(&self) -> bool {
        let _ = self.handle_events();
        self.finished.take()
    }
    pub fn hide(&mut self) {
        if self.last.take().is_some() {
            let _ = self.conn.unmap_window(self.window);
            let _ = self.conn.flush();
        }
    }
    pub fn display(&mut self, rows: &[Row], font: f32, editing: bool) {
        let [_, _, w, h] = self.area.get();
        let font = (font * self.scale).round() as i32;
        if self
            .last
            .as_ref()
            .is_some_and(|(s, old_w, old_h, old_font, old_edit)| {
                s == rows && (*old_w, *old_h, *old_font, *old_edit) == (w, h, font, editing)
            })
        {
            return;
        }
        if self.show(rows, w, h, font, editing).is_ok() {
            self.last = Some((rows.to_vec(), w, h, font, editing));
        }
    }

    fn place(&self, area: Area) -> Result<(), ReplyOrIdError> {
        if self.area.replace(area) != area {
            let change = ConfigureWindowAux::new()
                .x(area[0])
                .y(area[1])
                .width(area[2].max(1) as u32)
                .height(area[3].max(1) as u32);
            self.conn.configure_window(self.window, &change)?;
            self.conn.flush()?;
        }
        Ok(())
    }
    /// The mouse only reaches the window while its place is being chosen.
    fn handle_events(&self) -> Result<(), ReplyOrIdError> {
        let mut drag = self.drag.borrow_mut();
        let mut moved = None;
        while let Some(event) = self.conn.poll_for_event()? {
            match event {
                Event::ButtonPress(e) if e.detail == 1 => {
                    let twice = self
                        .clicked
                        .replace(Some(Instant::now()))
                        .is_some_and(|last| last.elapsed() < Duration::from_millis(400));
                    if twice {
                        self.finished.set(true);
                    }
                    let (from, area) = ((e.root_x.into(), e.root_y.into()), self.area.get());
                    *drag = Some(Drag {
                        edges: edges(area, from, self.scale),
                        from,
                        area,
                    });
                }
                Event::ButtonRelease(e) if e.detail == 1 => *drag = None,
                Event::MotionNotify(e) => {
                    let at = (e.root_x.into(), e.root_y.into());
                    match &*drag {
                        Some(drag) => {
                            let area = dragged(drag, at, self.scale);
                            if area != self.area.get() {
                                self.clicked.set(None);
                                moved = Some(area);
                            }
                        }
                        None => self.point(edges(self.area.get(), at, self.scale))?,
                    }
                }
                _ => {}
            }
        }
        match moved {
            Some(area) => self.place(area),
            None => Ok(()),
        }
    }
    /// Shows what dragging from here would do.
    fn point(&self, edges: [bool; 4]) -> Result<(), ReplyOrIdError> {
        // Glyphs of the font that every X server has for its cursors.
        let glyph = match edges {
            [true, _, true, _] => 134,
            [_, true, true, _] => 136,
            [true, _, _, true] => 12,
            [_, true, _, true] => 14,
            [true, ..] => 70,
            [_, true, ..] => 96,
            [_, _, true, _] => 138,
            [.., true] => 16,
            _ => 52,
        };
        let cursor = self.conn.generate_id()?;
        let (font, white) = (self.cursor_font, u16::MAX);
        self.conn.create_glyph_cursor(
            cursor,
            font,
            font,
            glyph,
            glyph + 1,
            0,
            0,
            0,
            white,
            white,
            white,
        )?;
        let change = ChangeWindowAttributesAux::new().cursor(cursor);
        self.conn.change_window_attributes(self.window, &change)?;
        self.conn.free_cursor(cursor)?;
        self.conn.flush()?;
        Ok(())
    }
    fn show(
        &self,
        rows: &[Row],
        w: i32,
        h: i32,
        font: i32,
        editing: bool,
    ) -> Result<(), ReplyOrIdError> {
        if w <= 0 || h <= 0 {
            return Ok(());
        }
        let (width, height) = (w as usize, h as usize);
        let image: Vec<u8> = picture(
            &self.renderer,
            rows,
            width,
            height,
            font as f32,
            self.scale,
            editing,
        )
        .iter()
        .flat_map(|c| u32::from_be_bytes([c.a(), c.r(), c.g(), c.b()]).to_ne_bytes())
        .collect();
        // As its background the picture stays without being drawn again.
        let pixmap = self.conn.generate_id()?;
        self.conn
            .create_pixmap(32, pixmap, self.window, w as u16, h as u16)?;
        let stride = width * 4;
        let lines = ((self.conn.maximum_request_bytes() - 64) / stride).max(1);
        for (i, part) in image.chunks(lines * stride).enumerate() {
            self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                pixmap,
                self.gc,
                w as u16,
                (part.len() / stride) as u16,
                0,
                (i * lines) as i16,
                0,
                32,
                part,
            )?;
        }
        let background = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
        self.conn
            .change_window_attributes(self.window, &background)?;
        self.conn.free_pixmap(pixmap)?;
        // Without an input area, clicks go to whatever is below.
        let all = [Rectangle {
            x: 0,
            y: 0,
            width: w as u16,
            height: h as u16,
        }];
        self.conn.shape_rectangles(
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            self.window,
            0,
            0,
            if editing { &all[..] } else { &[] },
        )?;
        let top = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        self.conn.configure_window(self.window, &top)?;
        self.conn.map_window(self.window)?;
        self.conn.clear_area(false, self.window, 0, 0, 0, 0)?;
        // Also finds out whether the display is still there.
        self.conn.sync()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{labels::Lang, runtime::Caption};
    use std::process::Command;

    fn mouse(args: &[&str]) {
        assert!(
            Command::new("xdotool")
                .args(args)
                .status()
                .unwrap()
                .success()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    #[test]
    #[ignore = "Opens windows on the display in DISPLAY and uses its mouse through xdotool"]
    fn clicks_pass_through_a_caption_until_its_place_is_chosen() {
        // A game in full screen that no window manager places, which is the harder case.
        let (conn, screen) = RustConnection::connect(None).unwrap();
        let screen = conn.setup().roots[screen].clone();
        let game = conn.generate_id().unwrap();
        let attributes = CreateWindowAux::new()
            .background_pixel(0x406040)
            .override_redirect(1)
            .event_mask(EventMask::BUTTON_PRESS);
        let (w, h) = (screen.width_in_pixels, screen.height_in_pixels);
        conn.create_window(
            screen.root_depth,
            game,
            screen.root,
            0,
            0,
            w,
            h,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &attributes,
        )
        .unwrap();
        conn.map_window(game).unwrap();
        conn.sync().unwrap();
        let clicks = || {
            let mut clicks = 0;
            while let Some(event) = conn.poll_for_event().unwrap() {
                clicks += usize::from(matches!(event, Event::ButtonPress(_)));
            }
            clicks
        };
        let caption = Caption {
            source: "Nice to meet you".into(),
            text: "만나서 반갑습니다".into(),
            ..Default::default()
        };
        let rows = [Row::new(&caption, Lang::Ko, true, false, false)];
        let bounds = Rect::from_min_size(pos2(100., 300.), vec2(600., 150.));
        let mut window = CaptionWindow::new(bounds).unwrap();
        window.display(&rows, 27., false);
        mouse(&["mousemove", "400", "370", "click", "1"]);
        assert_eq!(clicks(), 1);
        assert!(!window.finished_edit());
        let picture = |name: &str| {
            if let Ok(dir) = std::env::var("VRCLT_OUT") {
                let file = format!("{dir}/{name}.png");
                let _ = Command::new("import")
                    .args(["-window", "root", &file])
                    .status();
            }
        };
        picture("caption");

        window.display(&rows, 27., true);
        mouse(&["mousemove", "400", "370", "mousedown", "1"]);
        mouse(&["mousemove", "450", "400", "mouseup", "1"]);
        assert_eq!(clicks(), 0);
        let moved = bounds.translate(vec2(50., 30.));
        assert_eq!(window.bounds(), Some(moved));
        mouse(&["mousemove", "745", "475", "mousedown", "1"]);
        mouse(&["mousemove", "795", "495", "mouseup", "1"]);
        let larger = Rect::from_min_size(moved.min, vec2(650., 170.));
        assert_eq!(window.bounds(), Some(larger));
        window.display(&rows, 27., true);
        picture("caption-edit");
        assert!(!window.finished_edit());
        mouse(&["mousemove", "450", "400"]);
        mouse(&["click", "--repeat", "2", "--delay", "80", "1"]);
        assert!(window.finished_edit() && !window.finished_edit());

        window.display(&rows, 27., false);
        mouse(&["click", "1"]);
        assert_eq!(clicks(), 1);
        window.hide();
        assert!(window.last.is_none());
    }

    #[test]
    fn dragging_moves_or_resizes_but_keeps_room_for_a_caption() {
        let area = [100, 200, 800, 150];
        let drag = |at| Drag {
            edges: edges(area, at, 1.),
            from: at,
            area,
        };
        let inside = drag((500, 270));
        assert_eq!(dragged(&inside, (510, 250), 1.), [110, 180, 800, 150]);
        let corner = drag((895, 345));
        assert_eq!(dragged(&corner, (905, 365), 1.), [100, 200, 810, 170]);
        let left = drag((101, 270));
        assert_eq!(dragged(&left, (51, 300), 1.), [50, 200, 850, 150]);
        // The other side stays where it is.
        assert_eq!(dragged(&left, (2000, 270), 1.), [480, 200, 420, 150]);
    }
}
