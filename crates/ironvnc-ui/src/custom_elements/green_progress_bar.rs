use iced::widget::progress_bar::Style;
use iced_core::border::Radius;
use iced_core::{Background, Border, Color, Theme};

pub(crate) fn green_progress_bar(_theme: &Theme) -> Style {
    Style {
        background: Background::Color(Color::from_rgb(0.66, 0.66, 0.65)),
        bar: Background::Color(Color::from_rgb(0.3, 0.89, 0.3)),
        border: Border {
            color: Color::default(),
            width: 1.0,
            radius: Radius::from(5.0),
        },
    }
}
