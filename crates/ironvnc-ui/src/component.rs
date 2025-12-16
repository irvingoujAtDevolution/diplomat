use iced_core::{Element, text, theme};

pub trait Component {
    type Renderer: text::Renderer;
    type Theme: theme::Base;
    type Message: Send;

    fn update(&mut self, message: Self::Message);
    fn view(&self) -> Element<'_, Self::Message, Self::Theme, Self::Renderer>;
}
