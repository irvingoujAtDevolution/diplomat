use std::collections::VecDeque;

use iced::widget::{Text, column, container, scrollable, text_input};
use iced::{Element, Task, Theme};
use iced_core::{Color, Length};
use iced_winit::runtime::Program;

pub trait ClientChatMessageSender {
    fn send_client_message(&mut self, message: String);
}

#[derive(Debug, Clone)]
pub enum ChatMessage {
    ServerMessage(String),
    InputChanged(String),
    InputFinish,
}

#[derive(Debug, PartialEq)]
enum Peer {
    Client,
    Server,
}
pub struct ChatUi<S: ClientChatMessageSender> {
    messages: VecDeque<(Peer, String)>,
    pending_input: String,
    client_message_sender: S,
}
impl<S: ClientChatMessageSender> ChatUi<S> {
    pub fn new(client_message_sender: S) -> Self {
        ChatUi {
            messages: VecDeque::new(),
            pending_input: "".to_owned(),
            client_message_sender,
        }
    }
}

impl<S: ClientChatMessageSender> Program for ChatUi<S> {
    type Renderer = iced_tiny_skia::Renderer;
    type Theme = Theme;
    type Message = ChatMessage;

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            ChatMessage::ServerMessage(message) => {
                if !message.is_empty() {
                    self.messages.push_back((Peer::Server, message));
                }
            }
            ChatMessage::InputChanged(new_input) => {
                self.pending_input = new_input;
            }
            ChatMessage::InputFinish => {
                if !self.pending_input.is_empty() {
                    let input = core::mem::take(&mut self.pending_input);
                    self.messages.push_back((Peer::Client, input.clone()));
                    self.client_message_sender.send_client_message(input);
                }
            }
        }

        Task::none()
    }

    fn view(&self) -> iced_core::Element<'_, Self::Message, Self::Theme, Self::Renderer> {
        let input = text_input("Type here...", &self.pending_input)
            .on_input(ChatMessage::InputChanged)
            .on_submit(ChatMessage::InputFinish)
            .padding(15)
            .size(15);

        let messages: Element<'_, Self::Message, Self::Theme, Self::Renderer> =
            column(self.messages.iter().map(|(peer, message)| {
                let text_color = if *peer == Peer::Server {
                    // Solid red color for server messages.
                    // The color - https://www.color-name.com/solid-red.color.
                    Color::from_rgb8(201, 29, 34)
                } else {
                    // Solid blue color for client messages.
                    // The color - https://www.color-name.com/solid-blue.color.
                    Color::from_rgb8(38, 100, 245)
                };

                Text::new(format!("{peer:?}: {message}")).color(text_color).into()
            }))
            .spacing(10)
            .into();

        let content = column![messages, input].spacing(20).max_width(800);
        scrollable(container(content).padding(40).center_x(Length::Fill)).into()
    }
}
