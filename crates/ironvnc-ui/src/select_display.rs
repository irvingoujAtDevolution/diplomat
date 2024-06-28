use iced::widget::{button, column, container, scrollable, text};
use iced::{Command, Element, Theme};
use iced_core::{Alignment, Color, Length};
use iced_winit::runtime::Program;
use ironvnc_softbuffer::RemoteDisplay;

pub trait DisplaySelector {
    fn select_display(&mut self, display_id: u32);
}

#[derive(Debug, Clone, Copy)]
pub enum SelectDisplayMessage {
    SelectDisplay(u32),
}

pub struct DisplaySelectUI<S: DisplaySelector> {
    displays: Vec<(u32, RemoteDisplay)>,
    display_selector: S,
}

impl<S: DisplaySelector> DisplaySelectUI<S> {
    pub fn new(display_selector: S, mut displays: Vec<(u32, RemoteDisplay)>) -> Self {
        displays.sort_by(|(lhs_id, _), (rhs_id, _)| lhs_id.cmp(rhs_id));
        DisplaySelectUI {
            displays,
            display_selector,
        }
    }
}

impl<S: DisplaySelector> Program for DisplaySelectUI<S> {
    type Renderer = iced_tiny_skia::Renderer;
    type Theme = Theme;
    type Message = SelectDisplayMessage;

    fn update(&mut self, message: Self::Message) -> Command<Self::Message> {
        match message {
            SelectDisplayMessage::SelectDisplay(display_id) => {
                self.display_selector.select_display(display_id);
            }
        }
        Command::none()
    }

    fn view(&self) -> iced_core::Element<'_, Self::Message, Self::Theme, Self::Renderer> {
        let custom_button = |id: &u32, display: &RemoteDisplay| {
            let label = text(format!(
                "id: {}; w: {}; h: {}; sf: {}",
                id, display.width, display.height, display.scale_factor
            ))
            .size(18)
            .style(iced::theme::Text::Color(Color::BLACK));

            let button = button(label);

            button.on_press(SelectDisplayMessage::SelectDisplay(*id)).padding(8)
        };

        let displays: Element<'_, Self::Message, Self::Theme, Self::Renderer> = column(
            self.displays
                .iter()
                .map(|(index, display)| custom_button(index, display).into()),
        )
        .spacing(10)
        .into();

        let content = column![displays].spacing(20).align_items(Alignment::Center);
        scrollable(container(content).padding(20).width(Length::Fill).center_x()).into()
    }
}
