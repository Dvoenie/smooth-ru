use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, single, span, ui_color};
use crate::painter::TextStyle;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

pub fn push(v: &impl Interface, y: f32, speed: f32, s: Spring) -> Result<()> {
    let v: CompositionObject = v.cast()?;
    let a = v.Compositor()?.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetInitialVelocity(speed)?;
    a.SetFinalValue(&single(y)?)?;
    v.StartAnimation(h!("Offset.Y"), &a)
}

pub(crate) fn round_clip(c: &Compositor, r: Rect, radius: f32) -> Result<CompositionGeometricClip> {
    let geo = c.CreateRoundedRectangleGeometry()?;
    geo.SetOffset(v2(r.x, r.y))?;
    geo.SetSize(v2(r.w, r.h))?;
    let q = radius.min(r.w / 2.0).min(r.h / 2.0);
    geo.SetCornerRadius(v2(q, q))?;
    c.CreateGeometricClipWithGeometry(&geo)
}

pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<(Rect, Option<Instant>)>>,
}

impl Frame {
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get().filter(|a| a.1.is_none()).map(|a| a.0)
    }
    pub fn seen(&self) -> Option<Rect> {
        self.at.get().filter(|a| a.1.is_none_or(|end| Instant::now() < end)).map(|a| a.0)
    }
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let (was, shown) = (self.seen(), self.at().is_some());
        self.at.set(Some((r, None)));
        if !shown {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        self.hide_after(time, Duration::ZERO)
    }
    pub fn hide_after(&self, time: Duration, wait: Duration) -> Result<()> {
        let Some((r, end)) = self.at.get() else { return Ok(()) };
        let gone = Instant::now() + wait + time;
        if end.is_some_and(|t| t <= gone) {
            return Ok(());
        }
        self.at.set(Some((r, Some(gone))));
        fade(&self.visual, None, 0.0, time, wait)
    }
}

const THIN: f32 = 0.74;

pub struct Blob {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shape: CompositionSpriteShape,
    at: Cell<Rect>,
}
impl Blob {
    pub fn new(gfx: &Gfx, area: (f32, f32), r: Rect, radius: f32, col: Color) -> Result<Blob> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        let props = c.CreatePropertySet()?;
        for (n, v) in [(h!("a"), r.x), (h!("b"), r.right()), (h!("w"), r.w), (h!("h"), r.h), (h!("y"), r.cy()), (h!("r"), radius)] {
            props.InsertScalar(n, v)?;
        }
        let geo = c.CreateRoundedRectangleGeometry()?;
        let long = "Max(p.b - p.a, 1)";
        let high = format!("(p.h * Clamp(p.w / {long}, {THIN}, 1.08))");
        for (n, e) in [
            (h!("Offset"), format!("Vector2(p.a, p.y - {high} / 2)")),
            (h!("Size"), format!("Vector2({long}, {high})")),
            (h!("CornerRadius"), format!("Vector2(Min(p.r * p.h / {high}, {high} / 2), Min(p.r * p.h / {high}, {high} / 2))")),
        ] {
            let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
            e.SetReferenceParameter(h!("p"), &props)?;
            geo.StartAnimation(n, &e)?;
        }
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        visual.Shapes()?.Append(&shape)?;
        let b = Blob { visual, props, shape, at: Cell::new(r) };
        b.color(gfx, col)?;
        Ok(b)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        self.shape.SetFillBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)
    }
    pub fn go(&self, r: Rect, on: Option<(Spring, Spring)>) -> Result<()> {
        let was = self.at.replace(r);
        if was == r {
            return Ok(());
        }
        let right = r.x > was.x;
        let pace = |first: bool| on.map(|(lead, trail)| if first { lead } else { trail });
        for (n, v) in [(h!("w"), r.w), (h!("h"), r.h), (h!("y"), r.cy())] {
            go(&self.props, n, None, v, pace(true), Duration::ZERO)?;
        }
        go(&self.props, h!("a"), None, r.x, pace(!right), Duration::ZERO)?;
        go(&self.props, h!("b"), None, r.right(), pace(right), Duration::ZERO)
    }
}

pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

pub fn bars(w: f32, n: usize) -> (f32, f32) {
    let step = w / n as f32;
    (step, step * 0.62)
}
fn mix(i: usize, n: usize) -> (usize, usize, f32, f32) {
    if n <= BAR.len() {
        return (i, i, 0.0, 1.0);
    }
    let last = BAR.len() - 1;
    let at = i as f32 / (n - 1) as f32 * last as f32;
    let low = (at as usize).min(last - 1);
    (low, low + 1, at - low as f32, UNEVEN[i % UNEVEN.len()])
}
pub fn height(levels: &[f32; 5], i: usize, n: usize) -> f32 {
    let (a, b, t, share) = mix(i, n);
    (levels[a] * (1.0 - t) + levels[b] * t) * share
}
const UNEVEN: [f32; 7] = [0.62, 1.0, 0.74, 0.5, 0.92, 0.68, 0.84];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color, count: usize) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let (step, w) = bars(r.w, count);
        let w = w.round().max(2.0);
        let mut shapes = vec![];
        for n in BAR {
            props.InsertScalar(n, 0.0)?;
        }
        for i in 0..count {
            let (a, b, t, share) = mix(i, count);
            let level = if a == b { format!("p.{}", BAR[a]) } else { format!("Lerp(p.{}, p.{}, {t}) * {share}", BAR[a], BAR[b]) };
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * {level})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

const HALO: f32 = 5.0;
const HALO_STEPS: u8 = 10;
const HALO_LIGHT: f32 = 0.026;
const WAVE_LONG: f32 = 72.0;
const WAVE_TIME: Duration = Duration::from_millis(2400);
const WAVE_STOPS: usize = 16;
const WAVE_WHITE: f32 = 0.5;
const WAVE_LIGHT: f32 = 0.6;

fn sine(at: f32) -> f32 {
    0.5 - 0.5 * (at * std::f32::consts::TAU).cos()
}

pub struct Glow {
    pub visual: SpriteVisual,
    _light: Layer,
    _mask: Layer,
}
impl Glow {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, col: Color) -> Result<Glow> {
        let c = &gfx.compositor;
        let r = r.inset(-HALO * scale, -HALO * scale);
        let (w, h) = (r.w / scale, r.h / scale);
        let waves = (w / WAVE_LONG).ceil() + 1.0;
        let long = waves * WAVE_LONG;
        let bright = col.mix(Color::WHITE, WAVE_WHITE);
        let light = gfx.layer()?;
        light.paint(long, h, scale, |p| {
            let all = waves as usize * WAVE_STOPS;
            let stops: Vec<_> = (0..=all).map(|i| (i as f32 / all as f32, bright.alpha(WAVE_LIGHT * sine(i as f32 / WAVE_STOPS as f32)))).collect();
            p.fill_gradient(p.area(), 0.0, &stops, true)
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            for i in 0..HALO_STEPS {
                let a = p.area().inset(HALO * f32::from(i) / f32::from(HALO_STEPS), HALO * f32::from(i) / f32::from(HALO_STEPS));
                p.fill(a, a.h / 2.0, Color::WHITE.alpha(HALO_LIGHT));
            }
            let a = p.area().inset(HALO, HALO);
            p.fill(a, a.h / 2.0, Color::WHITE)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(light.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, -WAVE_LONG * scale)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(WAVE_TIME))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        light.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Glow { visual, _light: light, _mask: mask })
    }
}

pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, view: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        e.SetReferenceParameter(h!("p"), &strip.visual)?;
        Ok(e)
    };
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp(s.Size.Y - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr("Vector2(0, -s.Offset.Y - p.Offset.Y)".into())?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    pub fn attach(&self, v: &Visual, reach: f32, max: f32, down: bool) -> Result<()> {
        let c = v.Compositor()?;
        let d = if down { 'Y' } else { 'X' };
        let near = format!("Max(0, 1 - Abs(this.Target.Offset.{d} + this.Target.Size.{d} / 2 - l.x) / r)");
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}
