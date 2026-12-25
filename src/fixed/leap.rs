use super::Fix;

/// A motion in `N` directions, step by step, that can be run backwards to the
/// exact start.
///
/// It is the leapfrog: half a push, a move, half a push. Each of the three adds
/// something to one half of the state that depends only on the other half. So
/// taking away the same undoes it, whatever the rounding did. (Levesque and
/// Verlet, 1993.) Floats cannot do this, because their sums are rounded.
///
/// For motions without friction. With friction the past is squeezed together,
/// and no rounding can bring it back.
///
/// `P` places for the state, `H` for the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leap<const P: u32, const H: u32, const N: usize> {
    /// Where it is.
    pub place: [Fix<P>; N],
    /// How fast it goes.
    pub speed: [Fix<P>; N],
    step: Fix<H>,
    half: Fix<H>,
}

impl<const P: u32, const H: u32, const N: usize> Leap<P, H, N> {
    /// Starts it. The step is twice `half`, so that both are exact. `None` if
    /// that does not fit.
    pub fn new(place: [Fix<P>; N], speed: [Fix<P>; N], half: Fix<H>) -> Option<Self> {
        Some(Self {
            place,
            speed,
            step: half.add(half)?,
            half,
        })
    }

    /// One step on. `push` gives the acceleration at a place. It must depend on
    /// nothing else, or the way back is another one.
    ///
    /// `None` if something does not fit. Then nothing has changed.
    pub fn on(&mut self, push: impl Fn(&[Fix<P>; N]) -> Option<[Fix<P>; N]>) -> Option<()> {
        let mut s = *self;
        s.kick(&push, true)?;
        for (x, v) in s.place.iter_mut().zip(&s.speed) {
            *x = x.add(v.mul(s.step)?)?;
        }
        s.kick(&push, true)?;
        *self = s;
        Some(())
    }

    /// One step back: undoes [`Leap::on`] exactly.
    pub fn back(&mut self, push: impl Fn(&[Fix<P>; N]) -> Option<[Fix<P>; N]>) -> Option<()> {
        let mut s = *self;
        s.kick(&push, false)?;
        for (x, v) in s.place.iter_mut().zip(&s.speed) {
            *x = x.sub(v.mul(s.step)?)?;
        }
        s.kick(&push, false)?;
        *self = s;
        Some(())
    }

    fn kick(
        &mut self,
        push: &impl Fn(&[Fix<P>; N]) -> Option<[Fix<P>; N]>,
        on: bool,
    ) -> Option<()> {
        let a = push(&self.place)?;
        for (v, a) in self.speed.iter_mut().zip(&a) {
            let by = a.mul(self.half)?;
            *v = if on { v.add(by)? } else { v.sub(by)? };
        }
        Some(())
    }
}
