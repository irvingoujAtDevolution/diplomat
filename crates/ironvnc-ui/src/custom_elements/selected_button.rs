use iced::widget::button::{Status, Style};
use iced_core::border::Radius;
use iced_core::{Background, Border, Color, Theme};

pub(crate) fn selected_button(_theme: &Theme, state: Status) -> Style {
    match state {
        Status::Active => Style {
            background: Some(Background::Color(Color::from_rgb(0.3, 0.3, 0.9))),
            border: Border {
                color: Color::BLACK,
                width: 1.0,
                radius: Radius::from(5.0),
            },
            text_color: Color::WHITE,
            ..Style::default()
        },
        Status::Hovered => Style {
            background: Some(Background::Color(Color::from_rgb(0.4, 0.4, 1.0))),
            ..selected_button(_theme, Status::Active)
        },
        Status::Pressed => Style {
            background: Some(Background::Color(Color::from_rgb(0.2, 0.2, 0.8))),
            ..selected_button(_theme, Status::Active)
        },
        Status::Disabled => Style {
            background: Some(Background::Color(Color::from_rgb(0.5, 0.5, 0.5))),
            text_color: Color::from_rgb(0.3, 0.3, 0.3),
            ..selected_button(_theme, Status::Active)
        },
    }
}
