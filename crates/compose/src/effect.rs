//! Minimal effect graph nodes for `CompositionEffectFactory`: the compositor only needs to be
//! told which Direct2D effect it is and what its properties are.
use windows::core::*;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::Win32::Foundation::{E_INVALIDARG, E_POINTER};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;

pub enum Value {
    F32(f32),
    U32(u32),
    Bool(bool),
    Floats(Vec<f32>),
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
pub struct Effect {
    id: GUID,
    name: HSTRING,
    values: Vec<Value>,
    sources: Vec<IGraphicsEffectSource>,
    /// Properties that can be animated, by name, and their places among `values`.
    named: Vec<(&'static str, u32)>,
}

/// `D2D1_COMPOSITE_MODE`s.
pub const SOURCE_OVER: u32 = 0;
pub const PLUS: u32 = 9;

/// Keeps red and alpha, or green and blue: the two halves of a picture whose colours go separate ways. Applied to
/// premultiplied colour as it is, so that the halves add up to the picture again.
pub const ONLY_RED: [f32; 20] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
pub const NOT_RED: [f32; 20] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

impl Effect {
    fn of(id: GUID, values: Vec<Value>, sources: Vec<IGraphicsEffectSource>) -> Effect {
        Effect { id, name: HSTRING::new(), values, sources, named: vec![] }
    }
    pub fn saturation(source: IGraphicsEffectSource, amount: f32) -> IGraphicsEffect {
        Effect::of(CLSID_D2D1Saturation, vec![Value::F32(amount)], vec![source]).into()
    }
    pub fn blur(source: IGraphicsEffectSource, sigma: f32) -> IGraphicsEffect {
        // Deviation, optimisation (balanced), border (hard: no transparent edge creeping in).
        Effect::of(CLSID_D2D1GaussianBlur, vec![Value::F32(sigma), Value::U32(1), Value::U32(1)], vec![source]).into()
    }
    /// An affine transform, animatable as `<name>.TransformMatrix`. Linear sampling and a hard border, so that the
    /// edge of the picture does not fade in.
    pub fn transform(name: &str, source: IGraphicsEffectSource, m: [f32; 6]) -> IGraphicsEffect {
        let mut e = Effect::of(CLSID_D2D12DAffineTransform, vec![Value::U32(1), Value::U32(1), Value::Floats(m.to_vec()), Value::F32(0.0)], vec![source]);
        e.name = name.into();
        e.named = vec![("TransformMatrix", 2)];
        e.into()
    }
    /// A 5×4 colour matrix, row by row, applied to premultiplied colour as it is (`D2D1_COLORMATRIX_ALPHA_MODE_STRAIGHT`).
    pub fn color_matrix(source: IGraphicsEffectSource, m: [f32; 20]) -> IGraphicsEffect {
        Effect::of(CLSID_D2D1ColorMatrix, vec![Value::Floats(m.to_vec()), Value::U32(2), Value::Bool(false)], vec![source]).into()
    }
    /// The same, kept within 0–1.
    pub fn color_matrix_clamped(source: IGraphicsEffectSource, m: [f32; 20]) -> IGraphicsEffect {
        Effect::of(CLSID_D2D1ColorMatrix, vec![Value::Floats(m.to_vec()), Value::U32(2), Value::Bool(true)], vec![source]).into()
    }
    /// The sources one over the other, the first at the bottom.
    pub fn composite(mode: u32, sources: Vec<IGraphicsEffectSource>) -> IGraphicsEffect {
        Effect::of(CLSID_D2D1Composite, vec![Value::U32(mode)], sources).into()
    }
    /// `source` where `mask` is opaque.
    pub fn alpha_mask(source: IGraphicsEffectSource, mask: IGraphicsEffectSource) -> IGraphicsEffect {
        Effect::of(CLSID_D2D1AlphaMask, vec![], vec![source, mask]).into()
    }
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.clone())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    // The compositor asks through pointers of its own; the trait cannot be marked unsafe.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn GetNamedPropertyMapping(&self, name: &PCWSTR, index: *mut u32, mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        let asked = unsafe { name.to_string() }.unwrap_or_default();
        match self.named.iter().find(|(n, _)| n.eq_ignore_ascii_case(&asked)) {
            _ if index.is_null() || mapping.is_null() => Err(E_POINTER.into()),
            Some((_, i)) => unsafe {
                *index = *i;
                *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
                Ok(())
            },
            None => Err(E_INVALIDARG.into()),
        }
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        match self.values.get(i as usize) {
            Some(Value::F32(v)) => PropertyValue::CreateSingle(*v)?.cast(),
            Some(Value::U32(v)) => PropertyValue::CreateUInt32(*v)?.cast(),
            Some(Value::Bool(v)) => PropertyValue::CreateBoolean(*v)?.cast(),
            Some(Value::Floats(v)) => PropertyValue::CreateSingleArray(v)?.cast(),
            None => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        self.sources.get(i as usize).cloned().ok_or_else(|| E_INVALIDARG.into())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A colour matrix on one premultiplied pixel, as Direct2D does it with the straight alpha mode.
    fn apply(m: &[f32; 20], p: [f32; 4]) -> [f32; 4] {
        let mut o = [0.0; 4];
        for (c, v) in o.iter_mut().enumerate() {
            *v = (0..4).map(|i| p[i] * m[i * 4 + c]).sum::<f32>() + m[16 + c];
        }
        o
    }

    #[test]
    fn the_halves_add_up_to_the_picture() {
        let p = [0.3, 0.5, 0.2, 0.6];
        let (a, b) = (apply(&ONLY_RED, p), apply(&NOT_RED, p));
        assert_eq!(a[1] + a[2] + b[0], 0.0);
        for i in 0..4 {
            assert!((a[i] + b[i] - p[i]).abs() < 1e-6);
        }
    }
}

