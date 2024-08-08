use iced::widget::progress_bar;
use iced::widget::progress_bar::Appearance;
use iced_core::border::Radius;
use iced_core::{Background, Color};

pub struct GreenProgressBar;

impl GreenProgressBar {
    pub fn progress_bar() -> iced::theme::ProgressBar {
        iced::theme::ProgressBar::Custom(Box::new(Self))
    }
}

impl From<GreenProgressBar> for iced::theme::ProgressBar {
    fn from(_value: GreenProgressBar) -> Self {
        GreenProgressBar::progress_bar()
    }
}

impl progress_bar::StyleSheet for GreenProgressBar {
    type Style = iced::Theme;

    fn appearance(&self, _style: &Self::Style) -> Appearance {
        Appearance {
            background: Background::Color(Color::from_rgb(0.66, 0.66, 0.65)),
            bar: Background::Color(Color::from_rgb(0.3, 0.89, 0.3)),
            border_radius: Radius::from(5.0),
        }
    }
}
