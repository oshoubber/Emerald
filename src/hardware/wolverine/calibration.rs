//! Guided factory-range calibration. A measurement never changes the controller.
//! Only write one explicitly selected axis after rechecking its original record.
use super::{Channel, active, v4};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    LeftStick,
    RightStick,
    LeftTrigger,
    RightTrigger,
}
impl Axis {
    fn index(self) -> usize {
        self as usize
    }
    fn fields(self) -> (usize, usize) {
        match self {
            Self::LeftStick => (1, 6),
            Self::RightStick => (13, 6),
            Self::LeftTrigger => (25, 2),
            Self::RightTrigger => (29, 2),
        }
    }
    pub fn trigger(self) -> bool {
        self.index() >= 2
    }
    pub fn name(self) -> &'static str {
        ["Left stick", "Right stick", "Left trigger", "Right trigger"][self.index()]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub axis: Axis,
    pub original: [u16; 6],
    pub measured: [u16; 6],
    pub applied: bool,
}

fn packet(axis: Axis, v: [u16; 6]) -> [u8; 51] {
    let mut q = [0; 51];
    q[0] = 1 << axis.index();
    let (start, n) = axis.fields();
    for (pair, x) in q[start..].as_chunks_mut::<2>().0.iter_mut().take(n).zip(v) {
        pair.copy_from_slice(&x.to_be_bytes());
    }
    q
}
fn read(io: &mut impl Channel, axis: Axis) -> Result<[u16; 6], String> {
    let q = packet(axis, [0; 6]);
    let reply = io.command(12, 0x99, &q)?;
    if !matches!(reply.len(), 33 | 51) || reply[0] != q[0] {
        return Err("Calibration data unavailable for this input.".into());
    }
    let (start, n) = axis.fields();
    let mut v = [0; 6];
    for (field, pair) in v
        .iter_mut()
        .take(n)
        .zip(reply[start..].as_chunks::<2>().0.iter())
    {
        *field = u16::from_be_bytes([pair[0], pair[1]]);
    }
    Ok(v)
}

fn validate(pid: u16, axis: Axis, v: [u16; 6]) -> bool {
    if axis.trigger() {
        return v[0] < v[1] && v[1] <= 2048 && v[1] - v[0] >= 800 && v[2..] == [0; 4];
    }
    let max = if v4(pid) {
        8192
    } else if pid == 0x0a45 {
        1024
    } else {
        4096
    };
    v.as_chunks::<3>().0.iter().all(|a| {
        a[0].abs_diff(max / 2) <= max / 10
            && a[1] < a[0]
            && a[0] < a[2]
            && a[2] <= max
            && a[2] - a[1] >= max / 2
    })
}
fn compatible(axis: Axis, old: [u16; 6], new: [u16; 6]) -> bool {
    // Reject partial travel or a shifted center even if a raw sample looks plausible.
    let n = if axis.trigger() { 2 } else { 3 };
    old.chunks_exact(n)
        .zip(new.chunks_exact(n))
        .take(if axis.trigger() { 1 } else { 2 })
        .all(|(a, b)| {
            let span = a[n - 1].saturating_sub(a[n - 2]);
            span > 0 && a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= span / 8)
        })
}
fn raw(io: &mut impl Channel, axis: Axis) -> Result<[u16; 2], String> {
    let v = io.command(12, 0x98, &[0; 80])?;
    let i = [0, 4, 8, 10][axis.index()];
    if v.len() < 12 {
        return Err("Missing analog samples.".into());
    }
    let x = u16::from_be_bytes([v[i], v[i + 1]]);
    let y = if axis.trigger() {
        0
    } else {
        u16::from_be_bytes([v[i + 2], v[i + 3]])
    };
    Ok([x, y])
}
pub(super) fn measure(io: &mut impl Channel, slot: u8, axis: Axis) -> Result<Sample, String> {
    if axis.trigger() && !v4(io.pid()) {
        return Err("Trigger calibration requires a V4.".into());
    }
    let original = read(io, axis)?;
    if !validate(io.pid(), axis, original) {
        return Err("Could not verify the original calibration. No changes made.".into());
    }
    let mut low = [u16::MAX; 2];
    let mut high = [0; 2];
    let mut sum = [0u32; 2];
    let mut measured = [0; 6];
    for i in 0..116 {
        let pair = raw(io, axis)?;
        for k in 0..2 {
            low[k] = low[k].min(pair[k]);
            high[k] = high[k].max(pair[k]);
            if i < 16 {
                sum[k] += u32::from(pair[k]);
            }
            if i == 15
                && !axis.trigger()
                && high[k] - low[k] > (original[3 * k + 2] - original[3 * k + 1]) / 30
            {
                return Err("Hold the stick still at the start and try again.".into());
            }
        }
    }
    if axis.trigger() {
        measured[..2].copy_from_slice(&[low[0], high[0]]);
        if sum[0] / 16 + 180 < u32::from(high[0]) {
            return Err("Start with the trigger released.".into());
        }
    } else {
        for k in 0..2 {
            measured[k * 3..k * 3 + 3].copy_from_slice(&[(sum[k] / 16) as u16, low[k], high[k]]);
        }
    }
    if !validate(io.pid(), axis, measured)
        || !compatible(axis, original, measured)
        || active(io)? != slot
    {
        return Err("Incomplete travel or profile changed. No changes made.".into());
    }
    Ok(Sample {
        axis,
        original,
        measured,
        applied: false,
    })
}
pub(super) fn apply(io: &mut impl Channel, slot: u8, mut s: Sample) -> Result<Sample, String> {
    let (before, after) = if s.applied {
        (s.measured, s.original)
    } else {
        (s.original, s.measured)
    };
    if (s.axis.trigger() && !v4(io.pid()))
        || !validate(io.pid(), s.axis, before)
        || !validate(io.pid(), s.axis, after)
        || !compatible(s.axis, s.original, s.measured)
        || read(io, s.axis)? != before
        || active(io)? != slot
    {
        return Err("Calibration changed. Take a new measurement.".into());
    }
    if before != after {
        io.command(12, 0x19, &packet(s.axis, after))?;
    }
    if read(io, s.axis)? != after || active(io)? != slot {
        return Err("Calibration unconfirmed. Check the controller before retrying.".into());
    }
    s.applied = !s.applied;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestPad {
        axis: Axis,
        record: [u16; 6],
        writes: usize,
        samples: usize,
    }
    impl Channel for TestPad {
        fn pid(&self) -> u16 {
            0x0a7c
        }
        fn command(&mut self, c: u8, id: u8, data: &[u8]) -> Result<Vec<u8>, String> {
            match (c, id) {
                (5, 0x84) => Ok(vec![1]),
                (12, 0x99) => Ok(packet(self.axis, self.record).to_vec()),
                (12, 0x98) => {
                    let pair = if self.samples < 16 {
                        [4096u16; 2]
                    } else if self.samples % 2 == 1 {
                        [7280; 2]
                    } else {
                        [980; 2]
                    };
                    self.samples += 1;
                    let mut bytes = vec![0; 12];
                    bytes[4..6].copy_from_slice(&pair[0].to_be_bytes());
                    bytes[6..8].copy_from_slice(&pair[1].to_be_bytes());
                    Ok(bytes)
                }
                (12, 0x19) => {
                    assert_eq!(data[0], 2);
                    assert!(data[1..13].iter().chain(&data[25..]).all(|b| *b == 0));
                    for (i, x) in data[13..25].as_chunks::<2>().0.iter().enumerate() {
                        self.record[i] = u16::from_be_bytes([x[0], x[1]]);
                    }
                    self.writes += 1;
                    Ok(Vec::new())
                }
                _ => panic!(),
            }
        }
    }
    #[test]
    fn measure_check_apply_and_restore_one_stick() {
        let axis = Axis::RightStick;
        let original = [4096, 960, 7290, 4096, 960, 7290];
        let mut pad = TestPad {
            axis,
            record: original,
            writes: 0,
            samples: 0,
        };
        let sample = measure(&mut pad, 1, axis).unwrap();
        assert_eq!(pad.writes, 0);
        assert!(
            apply(
                &mut pad,
                1,
                Sample {
                    measured: [0; 6],
                    ..sample
                }
            )
            .is_err()
        );
        assert_eq!(pad.writes, 0);
        let saved = apply(&mut pad, 1, sample).unwrap();
        assert!(saved.applied);
        assert!(apply(&mut pad, 1, sample).is_err());
        apply(&mut pad, 1, saved).unwrap();
        assert_eq!(pad.record, original);
        assert_eq!(pad.writes, 2);
    }
}
