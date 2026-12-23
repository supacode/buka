//! How big the photo is drawn, and where: fitted to the window, as Photofix opens every photo,
//! or at a scale of its own and moved about, as View's zoom items, the dock's zoom buttons, a
//! pinch and a scroll leave it.
//!
//! Sizes and places are in points on the stage, the part of the window the photo is drawn in,
//! from its top-left. A photo's size is in its pixels.

/// Zoom In and Zoom Out go by this much: two steps double or halve the photo.
pub const STEP: f32 = std::f32::consts::SQRT_2;

/// The most a photo is enlarged: points a pixel.
const MOST: f32 = 32.0;

/// How far below fitted a photo can be made smaller: a quarter of it.
const LEAST: f32 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Zoom {
    /// The whole photo, as large as fits.
    #[default]
    Fit,
    /// `scale` points to a pixel, the photo's middle `pan` points from the stage's.
    At { scale: f32, pan: [f32; 2] },
}

impl Zoom {
    /// Actual Size: a point to a pixel, about the stage's middle.
    pub fn actual(self, stage: [f32; 2], photo: [f32; 2]) -> Zoom {
        let factor = 1.0 / self.scale(stage, photo);
        self.by(factor, None, stage, photo)
    }

    /// Points to a pixel.
    pub fn scale(self, stage: [f32; 2], photo: [f32; 2]) -> f32 {
        match self {
            Zoom::Fit => fit(stage, photo),
            Zoom::At { scale, .. } => scale,
        }
    }

    /// Where the photo is drawn on the stage: `[x, y, w, h]`.
    pub fn rect(self, stage: [f32; 2], photo: [f32; 2]) -> [f32; 4] {
        let scale = self.scale(stage, photo);
        let pan = match self {
            Zoom::Fit => [0.0; 2],
            Zoom::At { pan, .. } => pan,
        };
        let (w, h) = (photo[0] * scale, photo[1] * scale);
        [
            (stage[0] - w) / 2.0 + pan[0],
            (stage[1] - h) / 2.0 + pan[1],
            w,
            h,
        ]
    }

    /// Zoomed by `factor`, keeping what's under `at` on the stage (its middle, without one)
    /// where it is. A photo can't be enlarged past 32 points a pixel, or made smaller than a
    /// quarter of fitted; one zoomed back to fitted is fitted again.
    pub fn by(self, factor: f32, at: Option<[f32; 2]>, stage: [f32; 2], photo: [f32; 2]) -> Zoom {
        if !factor.is_finite() || factor <= 0.0 || !usable(stage, photo) {
            return self;
        }
        let fitted = fit(stage, photo);
        let old = self.scale(stage, photo);
        let new = (old * factor).clamp(fitted * LEAST, MOST.max(fitted));
        if (new / fitted - 1.0).abs() < 1e-3 {
            return Zoom::Fit;
        }
        let [x, y, ..] = self.rect(stage, photo);
        let at = at.unwrap_or([stage[0] / 2.0, stage[1] / 2.0]);
        // The pixel under `at`, which stays there.
        let pixel = [(at[0] - x) / old, (at[1] - y) / old];
        let (w, h) = (photo[0] * new, photo[1] * new);
        let pan = [
            at[0] - pixel[0] * new - (stage[0] - w) / 2.0,
            at[1] - pixel[1] * new - (stage[1] - h) / 2.0,
        ];
        Zoom::At { scale: new, pan }.kept_in(stage, photo)
    }

    /// Moved by `by` points. A fitted photo doesn't move.
    pub fn moved(self, by: [f32; 2], stage: [f32; 2], photo: [f32; 2]) -> Zoom {
        match self {
            Zoom::Fit => Zoom::Fit,
            Zoom::At { scale, pan } => Zoom::At {
                scale,
                pan: [pan[0] + by[0], pan[1] + by[1]],
            }
            .kept_in(stage, photo),
        }
    }

    /// Whether the photo is larger than the stage, so there's more of it to move into view.
    pub fn overflows(self, stage: [f32; 2], photo: [f32; 2]) -> bool {
        let [_, _, w, h] = self.rect(stage, photo);
        w > stage[0] + 0.5 || h > stage[1] + 0.5
    }

    /// Fitted, if it's been made smaller than that: where a pinch that ends with it so lets go.
    pub fn settled(self, stage: [f32; 2], photo: [f32; 2]) -> Zoom {
        match self {
            Zoom::At { scale, .. } if scale <= fit(stage, photo) * 1.001 => Zoom::Fit,
            zoom => zoom,
        }
    }

    /// With the photo moved no further than keeps the stage covered along a side where it's
    /// larger, and in the middle along a side where it's smaller.
    fn kept_in(self, stage: [f32; 2], photo: [f32; 2]) -> Zoom {
        let Zoom::At { scale, pan } = self else {
            return self;
        };
        let keep = |pan: f32, size: f32, room: f32| {
            let slack = ((size * scale - room) / 2.0).max(0.0);
            pan.clamp(-slack, slack)
        };
        Zoom::At {
            scale,
            pan: [
                keep(pan[0], photo[0], stage[0]),
                keep(pan[1], photo[1], stage[1]),
            ],
        }
    }
}

/// Points to a pixel for the whole photo to fit the stage, as large as it can.
pub fn fit(stage: [f32; 2], photo: [f32; 2]) -> f32 {
    if !usable(stage, photo) {
        return 1.0;
    }
    (stage[0] / photo[0]).min(stage[1] / photo[1])
}

fn usable(stage: [f32; 2], photo: [f32; 2]) -> bool {
    stage
        .iter()
        .chain(&photo)
        .all(|v| v.is_finite() && *v > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGE: [f32; 2] = [800.0, 600.0];
    const PHOTO: [f32; 2] = [4000.0, 2000.0];

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.01)
    }

    #[test]
    fn a_fitted_photo_fills_the_stage_one_way_and_sits_in_the_middle() {
        assert_eq!(fit(STAGE, PHOTO), 0.2);
        assert!(close(
            Zoom::Fit.rect(STAGE, PHOTO),
            [0.0, 100.0, 800.0, 400.0]
        ));
        assert!(!Zoom::Fit.overflows(STAGE, PHOTO));
    }

    #[test]
    fn actual_size_is_a_point_a_pixel_about_the_middle() {
        let actual = Zoom::Fit.actual(STAGE, PHOTO);
        assert_eq!(actual.scale(STAGE, PHOTO), 1.0);
        assert!(close(
            actual.rect(STAGE, PHOTO),
            [-1600.0, -700.0, 4000.0, 2000.0]
        ));
        assert!(actual.overflows(STAGE, PHOTO));
    }

    #[test]
    fn zooming_at_a_point_keeps_what_is_under_it_there() {
        let at = [200.0, 300.0];
        let zoomed = Zoom::Fit.by(2.0, Some(at), STAGE, PHOTO);
        let [x, y, ..] = zoomed.rect(STAGE, PHOTO);
        let scale = zoomed.scale(STAGE, PHOTO);
        // Under (200, 300) fitted was pixel (1000, 1000).
        assert!(((at[0] - x) / scale - 1000.0).abs() < 0.01);
        assert!(((at[1] - y) / scale - 1000.0).abs() < 0.01);
        // Near an edge, the photo goes no further than its edge meeting the stage's.
        let top = Zoom::Fit.by(2.0, Some([200.0, 150.0]), STAGE, PHOTO);
        assert_eq!(top.rect(STAGE, PHOTO)[1], 0.0);
    }

    #[test]
    fn zoom_in_then_out_comes_back() {
        let back = Zoom::Fit
            .by(STEP, None, STAGE, PHOTO)
            .by(1.0 / STEP, None, STAGE, PHOTO);
        assert_eq!(back, Zoom::Fit);
    }

    #[test]
    fn a_photo_stays_over_the_stage_and_a_small_one_in_its_middle() {
        let actual = Zoom::Fit.actual(STAGE, PHOTO);
        let far = actual.moved([1e6, -1e6], STAGE, PHOTO);
        // Right as far as its left edge reaching the stage's, up as far as its bottom reaching
        // the stage's.
        assert!(close(
            far.rect(STAGE, PHOTO),
            [0.0, -1400.0, 4000.0, 2000.0]
        ));
        let small = Zoom::Fit.by(0.5, None, STAGE, PHOTO);
        assert_eq!(small.moved([50.0, 50.0], STAGE, PHOTO), small);
        assert_eq!(Zoom::Fit.moved([50.0, 50.0], STAGE, PHOTO), Zoom::Fit);
    }

    #[test]
    fn zoom_stops_at_its_ends() {
        let tiny = Zoom::Fit.by(0.001, None, STAGE, PHOTO);
        assert_eq!(tiny.scale(STAGE, PHOTO), 0.05, "a quarter of fitted");
        let huge = Zoom::Fit.by(1e6, None, STAGE, PHOTO);
        assert_eq!(huge.scale(STAGE, PHOTO), 32.0);
        assert_eq!(Zoom::Fit.by(2.0, None, [0.0, 0.0], PHOTO), Zoom::Fit);
    }
}
