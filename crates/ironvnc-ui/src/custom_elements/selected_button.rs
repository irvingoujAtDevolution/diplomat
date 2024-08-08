use iced::widget::button;
use iced::widget::button::Appearance;
use iced_core::border::Radius;
use iced_core::{Background, Border, Color};

pub struct SelectedButton;

impl SelectedButton {
    pub fn button() -> iced::theme::Button {
        iced::theme::Button::Custom(Box::new(Self))
    }
}

impl From<SelectedButton> for iced::theme::Button {
    fn from(_value: SelectedButton) -> Self {
        SelectedButton::button()
    }
}

impl button::StyleSheet for SelectedButton {
    type Style = iced::Theme;

    fn active(&self, _style: &Self::Style) -> Appearance {
        Appearance {
            background: Some(Background::Color(Color::from_rgb(0.3, 0.3, 0.9))),
            border: Border {
                color: Color::BLACK,
                width: 1.0,
                radius: Radius::from(5.0),
            },
            text_color: Color::WHITE,
            ..Appearance::default()
        }
    }

    fn hovered(&self, style: &Self::Style) -> Appearance {
        Appearance {
            background: Some(Background::Color(Color::from_rgb(0.4, 0.4, 1.0))),
            ..self.active(style)
        }
    }

    fn pressed(&self, style: &Self::Style) -> Appearance {
        Appearance {
            background: Some(Background::Color(Color::from_rgb(0.2, 0.2, 0.8))),
            ..self.active(style)
        }
    }

    fn disabled(&self, style: &Self::Style) -> Appearance {
        Appearance {
            background: Some(Background::Color(Color::from_rgb(0.5, 0.5, 0.5))),
            text_color: Color::from_rgb(0.3, 0.3, 0.3),
            ..self.active(style)
        }
    }
}
