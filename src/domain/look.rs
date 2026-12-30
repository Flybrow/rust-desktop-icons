use super::{
    compat,
    grid::Align,
    icons::{self, LabelSize, Spacing},
    press::Click,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Corner {
    Square,
    Small,
    Medium,
    #[default]
    Round,
    Large,
    Larger,
}

impl Corner {
    pub const ALL: [Corner; 6] = [Corner::Square, Corner::Small, Corner::Medium, Corner::Round, Corner::Large, Corner::Larger];

    pub fn px(self) -> i32 {
        match self {
            Corner::Square => 0,
            Corner::Small => 4,
            Corner::Medium => 6,
            Corner::Round => 8,
            Corner::Large => 12,
            Corner::Larger => 16,
        }
    }

    pub fn label(self, square: &str) -> String {
        if self == Corner::Square { square.to_string() } else { format!("{} px", self.px()) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub color: u32,
    pub alpha: u8,
    pub icon: i32,
    pub tint: Option<u32>,
    pub chameleon: bool,
    pub auto_height: bool,
    pub labels: bool,
    #[serde(deserialize_with = "compat::or_default")]
    pub align: Align,
    #[serde(deserialize_with = "compat::or_default")]
    pub label_size: LabelSize,
    pub label_color: Option<u32>,
    #[serde(deserialize_with = "compat::or_default")]
    pub spacing: Spacing,
    pub browse: bool,
    #[serde(deserialize_with = "compat::or_default")]
    pub title_align: Align,
    #[serde(deserialize_with = "compat::or_default")]
    pub title_size: LabelSize,
    pub bar_color: Option<u32>,
    pub bar_hover: bool,
    pub wallpaper: bool,
    pub thumbs: bool,
    #[serde(deserialize_with = "compat::or_default")]
    pub corner: Corner,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "compat::or_default")]
    pub corners: Option<[Corner; 4]>,
    pub home: bool,
    pub list: bool,
    pub glass: bool,
    pub borderless: bool,
    #[serde(deserialize_with = "compat::or_default")]
    pub click: Click,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<std::path::PathBuf>,
    pub picture_alpha: u8,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            color: super::theme::DARK,
            alpha: 217,
            icon: icons::DEFAULT,
            tint: None,
            chameleon: false,
            auto_height: true,
            labels: true,
            align: Align::Left,
            label_size: LabelSize::Normal,
            label_color: None,
            spacing: Spacing::Normal,
            browse: true,
            title_align: Align::Center,
            title_size: LabelSize::Normal,
            bar_color: None,
            bar_hover: false,
            wallpaper: false,
            thumbs: true,
            corner: Corner::Round,
            corners: None,
            home: false,
            list: false,
            glass: false,
            borderless: false,
            click: Click::System,
            picture: None,
            picture_alpha: Self::alpha_for(40),
        }
    }
}

impl Look {
    pub fn bar(&self) -> u32 {
        self.bar_color.unwrap_or(self.color)
    }

    pub fn bar_px(&self) -> i32 {
        if self.glass { 40 } else { 34 }
    }

    pub const PERCENTS: [u32; 10] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
    pub const MIN: u8 = 25;

    pub fn percent(&self) -> u32 {
        Self::percent_of(self.alpha)
    }

    pub fn percent_of(alpha: u8) -> u32 {
        (alpha as u32 * 100 + 127) / 255
    }

    pub fn label(pct: u32) -> String {
        format!("{pct}%")
    }

    pub fn alpha_for(pct: u32) -> u8 {
        (pct.min(100) * 255 / 100) as u8
    }

    pub fn corner_at(&self, at: Spot) -> Corner {
        self.corners.map_or(self.corner, |c| c[at as usize])
    }

    pub fn radii(&self) -> [i32; 4] {
        self.corners.unwrap_or([self.corner; 4]).map(Corner::px)
    }

    pub fn radius(&self) -> i32 {
        self.radii().into_iter().max().unwrap_or(0)
    }

    pub fn uniform(&self) -> Option<Corner> {
        self.corners.is_none().then_some(self.corner)
    }

    pub fn set_corner(&mut self, at: Option<Spot>, c: Corner) {
        let mut all = self.corners.unwrap_or([self.corner; 4]);
        match at {
            Some(s) => all[s as usize] = c,
            None => all = [c; 4],
        }
        let same = all.iter().all(|x| *x == all[0]);
        (self.corner, self.corners) = if same { (all[0], None) } else { (self.corner, Some(all)) };
    }

    pub fn recolor(&mut self, c: u32) {
        (self.color, self.wallpaper) = (c, false);
    }

    pub fn flip_bar_hover(&mut self) {
        self.bar_hover ^= true;
        self.borderless &= !self.bar_hover;
    }

    pub fn flip_borderless(&mut self) {
        self.borderless ^= true;
        self.bar_hover &= !self.borderless;
    }

    pub(super) fn sanitized(mut self) -> Self {
        if let Some(c) = self.corners.filter(|c| c.iter().all(|x| *x == c[0])) {
            (self.corner, self.corners) = (c[0], None);
        }
        self.alpha = self.alpha.max(Self::MIN);
        self.picture_alpha = self.picture_alpha.max(Self::MIN);
        self.picture = self.picture.filter(|p| !p.as_os_str().is_empty());
        self.color &= 0xFF_FFFF;
        self.icon = icons::nearest(self.icon);
        self.tint = self.tint.map(|t| t & 0xFF_FFFF);
        self.label_color = self.label_color.map(|t| t & 0xFF_FFFF);
        self.bar_color = self.bar_color.map(|t| t & 0xFF_FFFF);
        self
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
