//! Оконный менеджер: только геометрия и порядок окон, без отрисовки.

use ratatui::layout::Rect;

pub const MIN_W: u16 = 24;
pub const MIN_H: u16 = 6;
pub const WORKSPACES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snap {
    Left,
    Right,
}

#[derive(Debug)]
pub struct Window<T> {
    pub id: u64,
    pub workspace: usize,
    pub rect: Rect,
    pub minimized: bool,
    pub fullscreen: bool,
    pub content: T,
}

/// Окна хранятся снизу вверх: последнее в списке находится поверх остальных.
#[derive(Debug)]
pub struct Wm<T> {
    pub windows: Vec<Window<T>>,
    pub workspace: usize,
    next_id: u64,
}

/// Помещает окно внутрь рабочей области.
pub fn clamp(r: Rect, area: Rect) -> Rect {
    let width = r.width.max(MIN_W).min(area.width);
    let height = r.height.max(MIN_H).min(area.height);
    Rect {
        x: r.x.clamp(area.x, area.right() - width),
        y: r.y.clamp(area.y, area.bottom() - height),
        width,
        height,
    }
}

impl<T> Wm<T> {
    pub fn new() -> Self {
        Self {
            windows: Vec::new(),
            workspace: 0,
            next_id: 1,
        }
    }

    pub fn open(&mut self, content: T, area: Rect) {
        let n = (self.next_id % 6) as u16;
        let width = area.width * 3 / 5;
        let height = area.height * 7 / 10;
        let rect = clamp(
            Rect::new(area.x + 4 + n * 4, area.y + 1 + n * 2, width, height),
            area,
        );
        self.windows.push(Window {
            id: self.next_id,
            workspace: self.workspace,
            rect,
            minimized: false,
            fullscreen: false,
            content,
        });
        self.next_id += 1;
    }

    /// Задаёт верхнему окну сохранённое положение.
    pub fn place(
        &mut self,
        workspace: usize,
        rect: Rect,
        minimized: bool,
        fullscreen: bool,
        area: Rect,
    ) {
        if let Some(w) = self.windows.last_mut() {
            w.workspace = workspace.min(WORKSPACES - 1);
            w.rect = clamp(rect, area);
            w.minimized = minimized;
            w.fullscreen = fullscreen;
        }
    }

    pub fn visible(&self, w: &Window<T>) -> bool {
        w.workspace == self.workspace && !w.minimized
    }

    pub fn focused_id(&self) -> Option<u64> {
        self.windows
            .iter()
            .rev()
            .find(|w| self.visible(w))
            .map(|w| w.id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Window<T>> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    pub fn focused_mut(&mut self) -> Option<&mut Window<T>> {
        let id = self.focused_id()?;
        self.get_mut(id)
    }

    pub fn raise(&mut self, id: u64) {
        if let Some(i) = self.windows.iter().position(|w| w.id == id) {
            let mut w = self.windows.remove(i);
            w.minimized = false;
            self.workspace = w.workspace;
            self.windows.push(w);
        }
    }

    /// Переключает фокус по кругу: верхнее окно уходит в самый низ.
    pub fn cycle(&mut self) {
        let focused = self.focused_id();
        if let Some(i) = self.windows.iter().position(|w| Some(w.id) == focused) {
            let w = self.windows.remove(i);
            self.windows.insert(0, w);
        }
    }

    pub fn close(&mut self, id: u64) {
        self.windows.retain(|w| w.id != id);
    }

    pub fn snap(&mut self, side: Snap, area: Rect) {
        if let Some(w) = self.focused_mut() {
            let half = area.width / 2;
            w.fullscreen = false;
            w.rect = match side {
                Snap::Left => Rect {
                    width: half,
                    ..area
                },
                Snap::Right => Rect {
                    x: area.x + half,
                    width: area.width - half,
                    ..area
                },
            };
        }
    }

    /// Раскладывает видимые окна сеткой.
    pub fn tile(&mut self, area: Rect) {
        let ws = self.workspace;
        let mut shown: Vec<&mut Window<T>> = self
            .windows
            .iter_mut()
            .filter(|w| w.workspace == ws && !w.minimized)
            .collect();
        let n = shown.len() as u16;
        if n == 0 {
            return;
        }
        shown.sort_by_key(|w| w.id);
        let cols = (1..=n).find(|c| c * c >= n).unwrap_or(1);
        let rows = n.div_ceil(cols);
        for (i, w) in shown.into_iter().enumerate() {
            let i = i as u16;
            let (col, row) = (i % cols, i / cols);
            // В последней строке окна растягиваются на всю ширину.
            let in_row = if row == rows - 1 {
                n - row * cols
            } else {
                cols
            };
            let (cw, rh) = (area.width / in_row, area.height / rows);
            w.fullscreen = false;
            w.rect = Rect {
                x: area.x + col * cw,
                y: area.y + row * rh,
                width: if col == in_row - 1 {
                    area.width - col * cw
                } else {
                    cw
                },
                height: if row == rows - 1 {
                    area.height - row * rh
                } else {
                    rh
                },
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 1,
        width: 120,
        height: 36,
    };

    #[test]
    fn clamp_keeps_window_inside() {
        let r = clamp(Rect::new(500, 500, 40, 10), AREA);
        assert_eq!((r.right(), r.bottom()), (AREA.right(), AREA.bottom()));
    }

    #[test]
    fn clamp_survives_tiny_screen() {
        let tiny = Rect::new(0, 1, 10, 3);
        assert_eq!(clamp(Rect::new(0, 0, 80, 24), tiny), tiny);
    }

    #[test]
    fn tile_covers_area() {
        let mut wm: Wm<()> = Wm::new();
        for _ in 0..3 {
            wm.open((), AREA);
        }
        wm.tile(AREA);
        let cells: u32 = wm.windows.iter().map(|w| w.rect.area()).sum();
        assert_eq!(cells, AREA.area());
    }

    #[test]
    fn cycle_changes_focus() {
        let mut wm: Wm<()> = Wm::new();
        wm.open((), AREA);
        wm.open((), AREA);
        assert_eq!(wm.focused_id(), Some(2));
        wm.cycle();
        assert_eq!(wm.focused_id(), Some(1));
    }
}
