use crate::gfx::{Gfx, Layer};
use crate::glass::{go, span, ui_color};
use crate::parts::{round_clip, Frame};
use crate::thumbs::Preview;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Matrix4x4, Vector2, Vector3};

pub struct Deck {
    pub visual: ContainerVisual,
}

impl Deck {
    pub fn new(gfx: &Gfx, centre: (f32, f32), distance: f32) -> Result<Deck> {
        let visual = gfx.compositor.CreateContainerVisual()?;
        let far = Matrix4x4 { M34: -1.0 / distance, ..Matrix4x4::translation(0.0, 0.0, 0.0) };
        visual.SetTransformMatrix(Matrix4x4::translation(-centre.0, -centre.1, 0.0) * far * Matrix4x4::translation(centre.0, centre.1, 0.0))?;
        Ok(Deck { visual })
    }
    pub fn raise(&self, c: &Card) -> Result<()> {
        let kids = self.visual.Children()?;
        if c.visual.Parent().is_ok() {
            kids.Remove(&c.visual)?;
        }
        kids.InsertAtTop(&c.visual)
    }
    pub fn remove(&self, c: &Card) {
        let _ = self.visual.Children().and_then(|k| k.Remove(&c.visual));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: (f32, f32),
    pub z: f32,
    pub turn: f32,
    pub shade: f32,
    pub alpha: f32,
}

pub struct Card {
    visual: ContainerVisual,
    shade: SpriteVisual,
    outline: Frame,
    fills: Rect,
    radius: f32,
    pub back: Layer,
    size: (f32, f32),
    free: Cell<bool>,
    _live: Option<Preview>,
}

impl Card {
    pub fn new(gfx: &Rc<Gfx>, win: isize, source: isize, size: (f32, f32), radius: f32, line: (f32, Color)) -> Result<Card> {
        let c = &gfx.compositor;
        let whole = Vector2 { X: size.0, Y: size.1 };
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(whole)?;
        visual.SetCenterPoint(Vector3 { X: size.0 / 2.0, Y: size.1 / 2.0, Z: 0.0 })?;
        visual.SetRotationAxis(Vector3 { X: 0.0, Y: 1.0, Z: 0.0 })?;
        let back = gfx.layer()?;
        let kids = visual.Children()?;
        kids.InsertAtTop(&back.visual)?;
        let live = Preview::new(gfx, win, source, rect(0.0, 0.0, size.0, size.1), 0.0).ok();
        if let Some(p) = &live {
            kids.InsertAtTop(&p.visual)?;
        }
        let r = live.as_ref().map_or(rect(0.0, 0.0, size.0, size.1), |p| p.fills);
        visual.SetClip(&round_clip(c, r, radius)?)?;
        let shade = c.CreateSpriteVisual()?;
        shade.SetSize(whole)?;
        shade.SetBrush(&c.CreateColorBrushWithColor(ui_color(Color::BLACK))?)?;
        kids.InsertAtTop(&shade)?;
        let outline = Frame::new(gfx, size, line.0, line.1)?;
        kids.InsertAtTop(&outline.visual)?;
        Ok(Card { visual, shade, outline, fills: r, radius, back, size, free: Cell::new(false), _live: live })
    }
    pub fn go(&self, p: Pose, on: Option<Spring>) -> Result<()> {
        if on.is_none() {
            return self.set(p);
        }
        self.free.set(false);
        let to = |name, v| go(&self.visual, name, None, v, on, Duration::ZERO);
        to(h!("Offset.X"), p.at.0 - self.size.0 / 2.0)?;
        to(h!("Offset.Y"), p.at.1 - self.size.1 / 2.0)?;
        to(h!("Offset.Z"), p.z)?;
        to(h!("RotationAngleInDegrees"), p.turn)?;
        to(h!("Opacity"), p.alpha)?;
        go(&self.shade, h!("Opacity"), None, p.shade, on, Duration::ZERO)
    }
    fn set(&self, p: Pose) -> Result<()> {
        if !self.free.replace(true) {
            for name in [h!("Offset.X"), h!("Offset.Y"), h!("Offset.Z"), h!("RotationAngleInDegrees"), h!("Opacity")] {
                self.visual.StopAnimation(name)?;
            }
            self.shade.StopAnimation(h!("Opacity"))?;
        }
        self.visual.SetOffset(Vector3 { X: p.at.0 - self.size.0 / 2.0, Y: p.at.1 - self.size.1 / 2.0, Z: p.z })?;
        self.visual.SetRotationAngleInDegrees(p.turn)?;
        self.visual.SetOpacity(p.alpha)?;
        self.shade.SetOpacity(p.shade)
    }
    pub fn mark(&self, on: bool, time: Duration) -> Result<()> {
        if on {
            self.outline.go(self.fills, self.radius, None, time)
        } else {
            self.outline.hide(time)
        }
    }
    pub fn slide(&self, way: &[Pose], time: Duration) -> Result<()> {
        self.free.set(false);
        let c = self.visual.Compositor()?;
        let (even, last) = (c.CreateLinearEasingFunction()?, way.len().saturating_sub(1).max(1) as f32);
        let along = |o: &CompositionObject, name: &HSTRING, of: &dyn Fn(&Pose) -> f32| -> Result<()> {
            let a = c.CreateScalarKeyFrameAnimation()?;
            for (i, p) in way.iter().enumerate() {
                a.InsertKeyFrameWithEasingFunction(i as f32 / last, of(p), &even)?;
            }
            a.SetDuration(span(time))?;
            o.StartAnimation(name, &a)
        };
        let v: CompositionObject = self.visual.cast()?;
        along(&v, h!("Offset.X"), &|p| p.at.0 - self.size.0 / 2.0)?;
        along(&v, h!("Offset.Y"), &|p| p.at.1 - self.size.1 / 2.0)?;
        along(&v, h!("Offset.Z"), &|p| p.z)?;
        along(&v, h!("RotationAngleInDegrees"), &|p| p.turn)?;
        along(&v, h!("Opacity"), &|p| p.alpha)?;
        along(&self.shade.cast()?, h!("Opacity"), &|p| p.shade)
    }
    pub fn fade(&self, on: Option<Spring>) -> Result<()> {
        self.free.set(false);
        go(&self.visual, h!("Opacity"), None, 0.0, on, Duration::ZERO)
    }
}
