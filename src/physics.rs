/// Critically damped / lightly underdamped spring integrator for smooth 60-120Hz dock motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub const fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    /// Snappy critically damped spring for dock magnification and smooth glide.
    pub const fn dock_fisheye(initial: f32) -> Self {
        Self::new(initial, 420.0, 41.0)
    }

    /// Lightly elastic Dynamic Island morph spring.
    pub const fn island_morph(initial: f32) -> Self {
        Self::new(initial, 310.0, 29.0)
    }

    /// Smooth ease spring for auto-hide slide in & slide out.
    pub const fn smooth(initial: f32) -> Self {
        Self::new(initial, 240.0, 31.0)
    }

    /// Silky, lightly elastic spring for the Dock Liquid Glass hover droplet glide.
    pub const fn liquid_droplet(initial: f32) -> Self {
        Self::new(initial, 340.0, 27.5)
    }

    /// Snappy spring for slider thumbs & toggle switch knobs.
    pub const fn liquid_thumb(initial: f32) -> Self {
        Self::new(initial, 480.0, 33.5)
    }

    /// Smooth organic morph spring for droplet expand transitions.
    pub const fn liquid_morph(initial: f32) -> Self {
        Self::new(initial, 360.0, 32.0)
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    /// Advances the spring by `dt` seconds (clamped for stability). Returns `true` while still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.001, 0.033);
        let disp = self.value - self.target;
        let force = -self.stiffness * disp - self.damping * self.velocity;
        self.velocity += force * dt;
        self.value += self.velocity * dt;

        if (self.value - self.target).abs() < 0.002 && self.velocity.abs() < 0.02 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.002 && self.velocity.abs() < 0.02
    }
}

/// Cosine-falloff fisheye scale curve matching ChalzDock's Liquid Glass feel.
pub fn fisheye_scale(distance: f32, radius: f32, max_scale: f32) -> f32 {
    if radius <= 0.0 || max_scale <= 1.0 || distance.abs() >= radius {
        return 1.0;
    }
    let normalized = distance / radius;
    let bell = (1.0 + (normalized * std::f32::consts::PI).cos()) * 0.5;
    1.0 + (max_scale - 1.0) * bell
}

/// Computes target magnification scales for a row/column of dock icon centers.
pub fn dock_item_scales(
    centers: &[f32],
    cursor_pos: Option<f32>,
    radius: f32,
    max_scale: f32,
) -> Vec<f32> {
    match cursor_pos {
        Some(cursor) => centers
            .iter()
            .map(|&center| fisheye_scale(center - cursor, radius, max_scale))
            .collect(),
        None => vec![1.0; centers.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_without_snap_gap() {
        let mut s = Spring::dock_fisheye(1.0);
        s.target = 1.48;
        for _ in 0..180 {
            s.step(1.0 / 60.0);
        }
        assert!((s.value - 1.48).abs() < 0.005);

        s.target = 1.0;
        for _ in 0..180 {
            s.step(1.0 / 60.0);
        }
        assert!(s.is_settled());
        assert_eq!(s.value, 1.0);
    }

    #[test]
    fn fisheye_curve_is_symmetric_and_bounded() {
        assert!((fisheye_scale(0.0, 90.0, 1.5) - 1.5).abs() < 1e-5);
        assert_eq!(fisheye_scale(90.0, 90.0, 1.5), 1.0);
        assert_eq!(fisheye_scale(-120.0, 90.0, 1.5), 1.0);
        assert_eq!(fisheye_scale(10.0, 90.0, 0.9), 1.0);
        assert!(
            (fisheye_scale(30.0, 90.0, 1.5) - fisheye_scale(-30.0, 90.0, 1.5)).abs() < 1e-5
        );
    }

    #[test]
    fn dock_item_scales_handles_hover_and_unhovered_states() {
        let centers = [40.0, 96.0, 152.0, 208.0];
        assert_eq!(
            dock_item_scales(&centers, None, 90.0, 1.48),
            vec![1.0, 1.0, 1.0, 1.0]
        );

        let hovered = dock_item_scales(&centers, Some(96.0), 90.0, 1.48);
        assert!((hovered[1] - 1.48).abs() < 1e-5);
        assert!(hovered[0] > 1.0 && hovered[0] < 1.48);
        assert!((hovered[0] - hovered[2]).abs() < 1e-5);
        assert_eq!(hovered[3], 1.0);
    }

    #[test]
    fn liquid_springs_glide_and_settle_cleanly() {
        let mut drop_x = Spring::liquid_droplet(100.0);
        drop_x.target = 340.0;
        let mut peak_vel = 0.0f32;
        for _ in 0..240 {
            drop_x.step(1.0 / 120.0);
            peak_vel = peak_vel.max(drop_x.velocity.abs());
        }
        assert!(peak_vel > 500.0);
        assert!(drop_x.is_settled());
        assert_eq!(drop_x.value, 340.0);

        let mut island = Spring::island_morph(0.0);
        island.target = 1.0;
        for _ in 0..120 {
            island.step(1.0 / 60.0);
        }
        assert!(island.is_settled());
        assert_eq!(island.value, 1.0);
    }
}
