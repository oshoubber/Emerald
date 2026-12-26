use super::*;

#[derive(Clone, Copy, Default)]
struct Held {
    target: usize,
    order: u64,
    command_layer: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Output(usize),
    Turbo(Turbo),
    Wheel(MouseAction),
    Command(bool),
}

impl Target {
    fn new(binding: &Assignment, shifted: bool) -> Self {
        match binding {
            Assignment::Key(key) => Self::Output(*key as usize),
            Assignment::Turbo(turbo) => Self::Turbo(*turbo),
            Assignment::Mouse(action) => action
                .button()
                .map_or(Self::Wheel(*action), |key| Self::Output(key as usize)),
            _ => Self::Command(shifted),
        }
    }
}

/// One input can change at most two outputs. Zero means no transition.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Pass,
    Turbo(Turbo),
    Block,
    Send { up: usize, down: usize },
    Wheel(MouseAction),
    Command { source: u16, shifted: bool },
    Stop,
}

/// No log, allocations, clocks, OS queries or cross-thread locks in the
/// event path. A key's output is chosen on its initial down, through repeats
/// and up, even when Hypershift or Gaming Mode changes in the meantime.
pub(super) struct Engine {
    base: [Target; COUNT],
    shifted: [Target; COUNT],
    layer: usize,
    peer: [usize; COUNT],
    pub watched: [bool; COUNT],
    held: [Held; COUNT],
    order: u64,
    owners: [usize; COUNT],
    active: [bool; COUNT],
    pub release_due: [bool; COUNT],
    block_tab: bool,
    block_f4: bool,
}

impl Engine {
    /// Only constructed from a validated config.
    pub fn new(config: &Config) -> Self {
        let mut base = std::array::from_fn(Target::Output);
        let mut watched = [false; COUNT];
        let mut layer = 0;
        if config.remaps_enabled {
            for (&from, to) in &config.standard {
                base[from as usize] = Target::new(to, false);
            }
            if !config.hypershift.is_empty() {
                layer = config.layer_key as usize;
                base[layer] = Target::Output(0);
            }
        }
        let mut shifted = base;
        if layer != 0 {
            for (&from, to) in &config.hypershift {
                shifted[from as usize] = Target::new(to, true);
            }
        }
        for key in 1..COUNT {
            for target in [base[key], shifted[key]] {
                if target != Target::Output(key) {
                    watched[key] = true;
                    if let Target::Output(output) = target {
                        watched[output] = true;
                    } else if let Target::Turbo(turbo) = target
                        && let Some(key) = turbo.output.button()
                    {
                        watched[key] = true;
                    }
                }
            }
        }
        watched[0] = false;
        let mut peer = [0; COUNT];
        if config.snap_enabled {
            for &[a, b] in &config.snap_pairs {
                watched[a as usize] = true;
                watched[b as usize] = true;
                peer[a as usize] = b as usize;
                peer[b as usize] = a as usize;
            }
        }
        for key in [VK_LCONTROL, VK_RCONTROL, VK_LSHIFT, VK_RSHIFT, VK_ESCAPE] {
            watched[key as usize] = true;
        }
        if config.gaming != GamingMode::Off {
            for key in [VK_LWIN, VK_RWIN, VK_APPS, VK_TAB, VK_F4, VK_LMENU, VK_RMENU] {
                watched[key as usize] = true;
            }
        }
        Self {
            base,
            shifted,
            layer,
            peer,
            watched,
            held: [Held::default(); COUNT],
            order: 0,
            owners: [0; COUNT],
            active: [false; COUNT],
            release_due: [false; COUNT],
            block_tab: config.block_alt_tab,
            block_f4: config.block_alt_f4,
        }
    }

    fn held(&self, key: u16) -> bool {
        self.held[key as usize].order != 0
    }

    pub fn owned(&self, target: usize) -> bool {
        self.owners[target] != 0
    }

    pub fn can_pulse(&self, key: usize, gaming: bool, alt: bool) -> bool {
        !self.owned(key) && !self.owned(self.peer[key]) && !self.blocked(key, gaming, alt)
    }

    pub fn target(&self, key: usize) -> usize {
        self.held[key].target
    }

    fn blocked(&self, target: usize, gaming: bool, alt: bool) -> bool {
        if !gaming {
            return false;
        }
        let alt = alt || self.active[VK_LMENU as usize] || self.active[VK_RMENU as usize];
        match target as u16 {
            VK_LWIN | VK_RWIN | VK_APPS => true,
            VK_TAB => self.block_tab && alt,
            VK_F4 => self.block_f4 && alt,
            _ => false,
        }
    }

    pub fn event(&mut self, key: usize, down: bool, gaming: bool, alt: bool) -> Action {
        if !self.watched[key] {
            return Action::Pass;
        }
        if !down {
            return self.release(key, gaming, alt);
        }
        // Always use the physical modifiers for the escape hatch.
        if key == VK_ESCAPE as usize
            && (self.held(VK_LCONTROL) || self.held(VK_RCONTROL))
            && (self.held(VK_LSHIFT) || self.held(VK_RSHIFT))
        {
            return Action::Stop;
        }
        let held = self.held[key];
        if held.order != 0 {
            // Autorepeat never changes Snap Tap priority.
            if held.target <= VK_XBUTTON2 as usize
                || !self.active[held.target]
                || self.blocked(held.target, gaming, alt)
            {
                return Action::Block;
            }
            return if held.target == key {
                Action::Pass
            } else {
                Action::Send {
                    up: 0,
                    down: held.target,
                }
            };
        }
        let binding = if self.held[self.layer].order != 0 {
            self.shifted[key]
        } else {
            self.base[key]
        };
        self.order += 1;
        self.held[key].order = self.order;
        let target = match binding {
            Target::Output(k) if !self.blocked(k, gaming, alt) => k,
            Target::Output(_) => 0,
            Target::Wheel(action) => return Action::Wheel(action),
            Target::Turbo(turbo) => return Action::Turbo(turbo),
            Target::Command(layer) => {
                self.held[key].command_layer = Some(layer);
                return Action::Block;
            }
        };
        self.held[key].target = target;
        if target == 0 {
            return Action::Block;
        }
        self.owners[target] += 1;
        if self.active[target] {
            return Action::Block;
        }
        self.active[target] = true;
        let other = self.peer[target];
        if self.active[other] {
            self.active[other] = false;
            return Action::Send {
                up: other,
                down: target,
            };
        }
        if key == target {
            // Preserve normal physical input, including a lone Snap Tap key.
            self.release_due[key] = other != 0;
            Action::Pass
        } else {
            Action::Send {
                up: 0,
                down: target,
            }
        }
    }

    fn release(&mut self, key: usize, gaming: bool, alt: bool) -> Action {
        let held = std::mem::take(&mut self.held[key]);
        if held.order == 0 {
            return Action::Pass; // Includes releases of keys pressed before activation.
        }
        let target = held.target;
        if let Some(shifted) = held.command_layer {
            return Action::Command {
                source: key as u16,
                shifted,
            };
        }
        if target == 0 {
            return Action::Block;
        }
        self.owners[target] -= 1;
        if !self.active[target] {
            return Action::Block;
        }
        let other = self.peer[target];
        let restore = self.owners[other] > 0 && !self.blocked(other, gaming, alt);
        if self.owners[target] > 0 {
            // Multiple physical keys can map to one output. Only an overlap
            // across both sides of that pair requires looking for the newest.
            let keep = !restore
                || self
                    .held
                    .iter()
                    .filter(|h| h.target == target || h.target == other)
                    .max_by_key(|h| h.order)
                    .is_some_and(|h| h.target == target);
            if keep {
                if key == target {
                    self.release_due[key] = true; // A native up is now deferred.
                }
                return Action::Block;
            }
        }
        self.active[target] = false;
        if restore {
            self.active[other] = true;
            return Action::Send {
                up: target,
                down: other,
            };
        }
        if key == target {
            self.release_due[key] = false;
            Action::Pass
        } else {
            Action::Send {
                up: target,
                down: 0,
            }
        }
    }

    // Record only injections actually accepted by Windows, including partial
    // batches. On teardown release only outputs we assumed responsibility for.
    pub fn accepted(&mut self, up: usize, down: usize, count: usize) {
        if up != 0 && count > 0 {
            self.release_due[up] = false;
        }
        if down != 0 && count > usize::from(up != 0) {
            self.release_due[down] = true;
        }
    }
}
