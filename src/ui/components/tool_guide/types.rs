use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Theme;
use gpui_kit::{Hsla, hsla};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideBadgeTone {
    Muted,
    Primary,
    Indigo,
    Amber,
    Green,
}

impl GuideBadgeTone {
    pub(super) fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Muted => theme.muted_foreground,
            Self::Primary => theme.primary,
            Self::Indigo => hsla(243.0 / 360.0, 0.75, 0.59, 1.0),
            Self::Amber => hsla(38.0 / 360.0, 0.92, 0.50, 1.0),
            Self::Green => hsla(152.0 / 360.0, 0.76, 0.40, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideBadgePlacement {
    LeadingFixed,
    Trailing,
}

#[derive(Debug, Clone, Copy)]
pub struct GuideCalloutItem {
    pub badge: Option<(&'static str, GuideBadgeTone)>,
    pub badge_placement: GuideBadgePlacement,
    pub icon: Option<LucideIcon>,
    pub title: &'static str,
    pub description: &'static str,
}

impl GuideCalloutItem {
    pub const fn icon(icon: LucideIcon, title: &'static str, description: &'static str) -> Self {
        Self {
            badge: None,
            badge_placement: GuideBadgePlacement::Trailing,
            icon: Some(icon),
            title,
            description,
        }
    }

    pub const fn with_badge(
        icon: LucideIcon,
        badge_label: &'static str,
        badge_tone: GuideBadgeTone,
        title: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            badge: Some((badge_label, badge_tone)),
            badge_placement: GuideBadgePlacement::Trailing,
            icon: Some(icon),
            title,
            description,
        }
    }

    pub const fn leading_badge(
        badge_label: &'static str,
        badge_tone: GuideBadgeTone,
        title: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            badge: Some((badge_label, badge_tone)),
            badge_placement: GuideBadgePlacement::LeadingFixed,
            icon: None,
            title,
            description,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ToolGuideStep {
    pub nav_label: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub icon: LucideIcon,
    pub flow_stages: &'static [&'static str],
    pub items: &'static [GuideCalloutItem],
    pub tip: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct ToolGuide {
    pub title: &'static str,
    pub steps: &'static [ToolGuideStep],
}
