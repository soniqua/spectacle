#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    pub fn overlap(self, other: Self) -> f64 {
        (self.right().min(other.right()) - self.x.max(other.x)).max(0.0)
            * (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0)
    }

    pub fn constrained_to(mut self, bounds: Self) -> Self {
        self.x = self
            .x
            .clamp(bounds.x, (bounds.right() - self.w).max(bounds.x));
        self.y = self
            .y
            .clamp(bounds.y, (bounds.bottom() - self.h).max(bounds.y));
        self
    }

    fn contains_centered(self, other: Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
            && (other.x + other.w / 2.0 - self.x - self.w / 2.0).abs() <= 1.0
            && (other.y + other.h / 2.0 - self.y - self.h / 2.0).abs() <= 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Center,
    Maximize,
    Left,
    Right,
    Top,
    Bottom,
    UpperLeft,
    LowerLeft,
    UpperRight,
    LowerRight,
    NextDisplay,
    PreviousDisplay,
    NextThird,
    PreviousThird,
    Larger,
    Smaller,
    Undo,
    Redo,
}

impl Action {
    pub fn destination(self, current: Rect, screen: Rect) -> Rect {
        use Action::*;
        match self {
            Center => center(current, screen),
            Maximize => screen,
            NextDisplay | PreviousDisplay => {
                if current.w <= screen.w && current.h <= screen.h {
                    center(current, screen)
                } else {
                    screen
                }
            }
            Left | Right | UpperLeft | LowerLeft | UpperRight | LowerRight => {
                let mut row = screen;
                if matches!(self, UpperLeft | UpperRight | LowerLeft | LowerRight) {
                    row.h = (screen.h / 2.0).floor();
                    if matches!(self, LowerLeft | LowerRight) {
                        row.y = screen.bottom() - row.h;
                    }
                }
                cycle_half(
                    current,
                    row,
                    true,
                    matches!(self, Right | UpperRight | LowerRight),
                )
            }
            Top | Bottom => cycle_half(current, screen, false, self == Bottom),
            NextThird | PreviousThird => cycle_thirds(current, screen, self == NextThird),
            Larger => resize(current, screen, 30.0),
            Smaller => resize(current, screen, -30.0),
            Undo | Redo => current,
        }
    }
}

fn center(mut window: Rect, screen: Rect) -> Rect {
    window.x = screen.x + ((screen.w - window.w) / 2.0 + 0.5).floor();
    window.y = screen.y + (screen.h - window.h) - ((screen.h - window.h) / 2.0 + 0.5).floor();
    window
}

fn cycle_half(current: Rect, area: Rect, horizontal: bool, far: bool) -> Rect {
    let tile = |fraction: f64, half: bool| {
        let mut result = area;
        if horizontal {
            result.w = (area.w * fraction).floor();
            if far {
                result.x = if half {
                    area.x + result.w
                } else {
                    area.right() - result.w
                };
            }
        } else {
            result.h = (area.h * fraction).floor();
            if far {
                result.y = area.bottom() - result.h;
            }
        }
        result
    };

    let half = tile(0.5, true);
    let two_thirds = tile(2.0 / 3.0, false);
    if half.contains_centered(current) {
        two_thirds
    } else if two_thirds.contains_centered(current) {
        tile(1.0 / 3.0, false)
    } else {
        half
    }
}

fn cycle_thirds(current: Rect, screen: Rect, forward: bool) -> Rect {
    let w = (screen.w / 3.0).floor();
    let h = (screen.h / 3.0).floor();
    let thirds: [Rect; 6] = std::array::from_fn(|index| {
        if index < 3 {
            Rect {
                x: screen.x + w * index as f64,
                w,
                ..screen
            }
        } else {
            Rect {
                y: screen.y + h * (index - 3) as f64,
                h,
                ..screen
            }
        }
    });
    match thirds
        .iter()
        .position(|tile| tile.contains_centered(current))
    {
        Some(index) => thirds[(index + if forward { 1 } else { 5 }) % thirds.len()],
        None => thirds[0],
    }
}

fn resize(window: Rect, screen: Rect, delta: f64) -> Rect {
    let near = |a: f64, b: f64| (a - b).abs() <= 5.0;
    let left = near(window.x, screen.x);
    let right = near(window.right(), screen.right());
    let top = near(window.y, screen.y);
    let bottom = near(window.bottom(), screen.bottom());
    let shrink_from_maximized = delta < 0.0 && left && right && top && bottom;
    let mut result = Rect {
        x: window.x - delta / 2.0,
        y: window.y - delta / 2.0,
        w: (window.w + delta).min(screen.w),
        h: (window.h + delta).min(screen.h),
    };
    if !shrink_from_maximized {
        if left && right {
            result.w = screen.w;
        }
        if top && bottom {
            result.h = screen.h;
        }
        if left {
            result.x = screen.x;
        } else if right {
            result.x = screen.right() - result.w;
        }
        if top {
            result.y = screen.y;
        } else if bottom {
            result.y = screen.bottom() - result.h;
        }
    }
    if result.w <= (screen.w / 4.0).floor() || result.h <= (screen.h / 4.0).floor() {
        window
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: -1200.0,
        y: 24.0,
        w: 1200.0,
        h: 900.0,
    };

    #[test]
    fn upper_right_cycles_width_and_keeps_its_edges() {
        let mut window = Rect::default();
        for width in [600.0, 800.0, 400.0, 600.0] {
            window = Action::UpperRight.destination(window, SCREEN);
            assert_eq!(
                window,
                Rect {
                    x: -width,
                    y: 24.0,
                    w: width,
                    h: 450.0
                }
            );
        }
    }

    #[test]
    fn thirds_wrap_in_both_directions() {
        let first = Action::NextThird.destination(Rect::default(), SCREEN);
        let last = Action::PreviousThird.destination(first, SCREEN);
        assert_eq!(
            last,
            Rect {
                y: 624.0,
                h: 300.0,
                ..SCREEN
            }
        );
        assert_eq!(Action::NextThird.destination(last, SCREEN), first);
    }

    #[test]
    fn moving_displays_preserves_size_when_it_fits() {
        let window = Rect {
            x: 300.0,
            y: 80.0,
            w: 600.0,
            h: 500.0,
        };
        assert_eq!(
            Action::NextDisplay.destination(window, SCREEN),
            Rect {
                x: -900.0,
                y: 224.0,
                ..window
            }
        );
        assert_eq!(
            Action::PreviousDisplay.destination(
                Rect {
                    w: 1600.0,
                    ..window
                },
                SCREEN
            ),
            SCREEN
        );
    }
}
