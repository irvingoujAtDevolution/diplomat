use std::path::PathBuf;

use iced::widget::{
    button, checkbox, column, container, progress_bar, row, scrollable, text, text_input, Button, Column, Scrollable,
};
use iced::{Command, Theme};
use iced_core::{Alignment, Length};
use iced_winit::runtime::Program;
use ironvnc_softbuffer::{RemoteDrive, RemoteItem, RemoteItemType};
use tracing::{error, warn};

use crate::custom_elements::{GreenProgressBar, SelectedButton};

const PARENT_DIR_NAME: &str = "..";
const OPEN_DIRECTORY_BUTTON_TEXT: &str = "Open Directory";
const CREATE_BUTTON_TEXT: &str = "Create Directory";
const DOWNLOAD_BUTTON_TEXT: &str = "Download";
const DELETE_BUTTON_TEXT: &str = "Delete";
const RENAME_BUTTON_TEXT: &str = "Rename";
const COMPRESSION_CHECKBOX_TEXT: &str = "Compression";

pub trait FileTransferUIMessageSender {
    fn change_directory(&mut self, directory_path: PathBuf);
    fn upload_item(&self, file_path: PathBuf, dst_path: PathBuf, compression: bool);
    fn download_file(&self, file_path: PathBuf, compression: bool);
    fn download_directory(&self, file_path: PathBuf, compression: bool);
    fn delete_item(&self, file_path: PathBuf);
    fn create_directory(&self, file_path: PathBuf);
    fn rename_item(&self, path: PathBuf, new_path: PathBuf);
}

#[derive(Debug, Clone)]
pub enum FileTransferUIMessage {
    ChangeDirectory(PathBuf),
    Select(RemoteItem),
    UpdateContent(FileTransferUIContent),
    ItemDropped(PathBuf),
    DownloadItem(RemoteItem),
    CompressionCheckboxToggled(bool),
    FileTransferStateChanged(FileTransferState),
    DeleteItem(PathBuf),
    CreateDirectory,
    RenameItem,
    ChangeInputState(InputState),
    InputChanged(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileTransferState {
    Idle,
    Ongoing { progress: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputState {
    Invisible,
    Rename { new_name: String },
    Create { name: String },
}

#[derive(Debug, Clone)]
pub enum FileTransferUIContent {
    Drives {
        entries: Vec<RemoteDrive>,
    },
    Files {
        directory_path: PathBuf,
        entries: Vec<RemoteItem>,
    },
}

pub struct CurrentDirectory {
    directory_path: PathBuf,
    entries: Vec<RemoteItem>,
}

impl CurrentDirectory {
    pub fn new() -> Self {
        Self {
            directory_path: PathBuf::new(),
            entries: Vec::new(),
        }
    }
}

pub struct FileTransferUI<S: FileTransferUIMessageSender> {
    current_directory: CurrentDirectory,
    drives: Vec<RemoteDrive>,
    selected: Option<RemoteItem>,
    compression: bool,
    file_transfer_progress: FileTransferState,
    input_state: InputState,
    file_transfer_ui: S,
}

impl<S: FileTransferUIMessageSender> FileTransferUI<S> {
    pub fn new(file_transfer_ui: S) -> Self {
        FileTransferUI {
            current_directory: CurrentDirectory::new(),
            drives: Vec::new(),
            selected: None,
            compression: true,
            file_transfer_progress: FileTransferState::Idle,
            input_state: InputState::Invisible,
            file_transfer_ui,
        }
    }

    fn list_drives(&self) -> Column<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        column(self.drives.iter().map(|drive| {
            button(text(drive.letter.to_string()).horizontal_alignment(iced::alignment::Horizontal::Center))
                .on_press(FileTransferUIMessage::ChangeDirectory(PathBuf::from(
                    drive.letter.to_string() + ":\\",
                )))
                .width(40)
                .into()
        }))
        .spacing(10)
        .padding(10)
        .align_items(Alignment::Center)
    }

    fn list_entries(&self) -> Scrollable<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        scrollable(
            container(
                column(self.current_directory.entries.iter().map(|file_data| {
                    let mut entry: Button<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> =
                        button(text(file_data.name.to_string()))
                            .on_press(FileTransferUIMessage::Select(file_data.clone()))
                            .width(Length::Fill);

                    if self.selected.as_ref() == Some(file_data) {
                        entry = entry.style(SelectedButton);
                    }
                    entry.into()
                }))
                .spacing(5)
                .padding(10)
                .align_items(Alignment::Start),
            )
            .center_y()
            .width(Length::Shrink),
        )
    }

    fn open_directory_button(&self) -> Button<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        let mut open_dir_button = button(text(OPEN_DIRECTORY_BUTTON_TEXT)).padding(8);
        if let Some(file_data) = &self.selected {
            if file_data.ty == RemoteItemType::Directory && self.file_transfer_progress == FileTransferState::Idle {
                let mut path = PathBuf::new();

                if file_data.name == PARENT_DIR_NAME {
                    if let Some(parent) = self.current_directory.directory_path.as_path().parent() {
                        parent.clone_into(&mut path);
                    } else {
                        error!(?path, "Invalid path")
                    }
                } else {
                    path.push(&self.current_directory.directory_path);
                    path.push(&file_data.name);
                }
                open_dir_button = open_dir_button.on_press(FileTransferUIMessage::ChangeDirectory(path));
            }
        };
        open_dir_button
    }

    fn create_directory_button(&self) -> Button<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        let mut create_button = button(text(CREATE_BUTTON_TEXT)).padding(8);
        if self.file_transfer_progress == FileTransferState::Idle
            && self.selected.is_none()
            && self.current_directory.directory_path != PathBuf::from("")
        {
            match self.input_state {
                InputState::Invisible => {
                    create_button =
                        create_button.on_press(FileTransferUIMessage::ChangeInputState(InputState::Create {
                            name: String::new(),
                        }))
                }
                InputState::Rename { .. } => (),
                InputState::Create { .. } => {
                    create_button = create_button.on_press(FileTransferUIMessage::CreateDirectory)
                }
            }
        };
        create_button
    }

    fn download_button(&self) -> Button<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        let mut download_button = button(text(DOWNLOAD_BUTTON_TEXT)).padding(8);

        if let Some(file_data) = &self.selected {
            if file_data.name != PARENT_DIR_NAME && self.file_transfer_progress == FileTransferState::Idle {
                download_button = download_button.on_press(FileTransferUIMessage::DownloadItem(file_data.clone()));
            }
        }
        download_button
    }

    fn delete_button(&self) -> Button<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        let mut delete_button = button(text(DELETE_BUTTON_TEXT)).padding(8);

        if let Some(file_data) = &self.selected {
            if file_data.name != PARENT_DIR_NAME && self.file_transfer_progress == FileTransferState::Idle {
                delete_button =
                    delete_button.on_press(FileTransferUIMessage::DeleteItem(PathBuf::from(&file_data.name)));
            }
        }
        delete_button
    }

    fn rename_button(&self) -> Button<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        let mut rename_button = button(text(RENAME_BUTTON_TEXT)).padding(8);
        if let Some(selected) = &self.selected {
            if self.file_transfer_progress == FileTransferState::Idle && selected.name != PARENT_DIR_NAME {
                match self.input_state {
                    InputState::Invisible => {
                        rename_button =
                            rename_button.on_press(FileTransferUIMessage::ChangeInputState(InputState::Rename {
                                new_name: String::new(),
                            }))
                    }
                    InputState::Rename { .. } => {
                        rename_button = rename_button.on_press(FileTransferUIMessage::RenameItem)
                    }
                    InputState::Create { .. } => (),
                }
            }
        };
        rename_button
    }

    fn compression_checkbox(&self) -> Column<'_, FileTransferUIMessage, Theme, iced_tiny_skia::Renderer> {
        column!(checkbox(COMPRESSION_CHECKBOX_TEXT, self.compression)
            .on_toggle(FileTransferUIMessage::CompressionCheckboxToggled))
        .padding(8)
        .align_items(Alignment::Center)
    }
}

impl<S: FileTransferUIMessageSender> Program for FileTransferUI<S> {
    type Renderer = iced_tiny_skia::Renderer;
    type Theme = Theme;
    type Message = FileTransferUIMessage;

    fn update(&mut self, message: Self::Message) -> Command<Self::Message> {
        match message {
            FileTransferUIMessage::ChangeDirectory(name) => {
                self.selected = None;
                self.file_transfer_ui.change_directory(name);
                self.input_state = InputState::Invisible;
            }
            FileTransferUIMessage::Select(file_data) => {
                self.selected = Some(file_data);

                // if user selects another item it's not obvious which one he wants to rename,
                // so we're just canceling this operation
                if let InputState::Rename { .. } = self.input_state {
                    self.input_state = InputState::Invisible;
                }
            }
            FileTransferUIMessage::UpdateContent(content) => match content {
                FileTransferUIContent::Drives { entries } => {
                    self.drives = entries;
                }
                FileTransferUIContent::Files {
                    directory_path,
                    entries,
                } => {
                    self.current_directory.directory_path = directory_path;
                    self.current_directory.entries = entries;
                }
            },
            FileTransferUIMessage::ItemDropped(path) => {
                if !self.current_directory.directory_path.as_os_str().is_empty() {
                    if self.file_transfer_progress == FileTransferState::Idle {
                        self.file_transfer_ui.upload_item(
                            path,
                            PathBuf::from(&self.current_directory.directory_path),
                            self.compression,
                        );
                    } else {
                        warn!("File transfer is in progress. Wait until it completes");
                    }
                } else {
                    warn!("Before sending the file to the server, select the directory where you want to save it");
                }
            }
            FileTransferUIMessage::DownloadItem(item) => {
                let mut file_path = self.current_directory.directory_path.clone();
                file_path.push(&item.name);
                match item.ty {
                    RemoteItemType::Directory => self.file_transfer_ui.download_directory(file_path, self.compression),
                    RemoteItemType::File => self.file_transfer_ui.download_file(file_path, self.compression),
                }
            }
            FileTransferUIMessage::CompressionCheckboxToggled(value) => self.compression = value,
            FileTransferUIMessage::FileTransferStateChanged(state) => {
                if let FileTransferState::Idle = state {
                    let _ = self.update(FileTransferUIMessage::ChangeDirectory(
                        self.current_directory.directory_path.clone(),
                    ));
                }
                self.file_transfer_progress = state;
            }
            FileTransferUIMessage::DeleteItem(file_name) => {
                let mut file_path = self.current_directory.directory_path.clone();
                file_path.push(&file_name);

                self.file_transfer_ui.delete_item(file_path);
                let _ = self.update(FileTransferUIMessage::ChangeDirectory(
                    self.current_directory.directory_path.clone(),
                ));
            }
            FileTransferUIMessage::CreateDirectory => {
                if let InputState::Create { name } = &self.input_state {
                    let mut file_path = self.current_directory.directory_path.clone();
                    file_path.push(name);
                    self.file_transfer_ui.create_directory(file_path);
                    let _ = self.update(FileTransferUIMessage::ChangeDirectory(
                        self.current_directory.directory_path.clone(),
                    ));
                }
            }
            FileTransferUIMessage::ChangeInputState(new_state) => self.input_state = new_state,
            FileTransferUIMessage::InputChanged(new_value) => match &self.input_state {
                InputState::Invisible => {}
                InputState::Rename { .. } => self.input_state = InputState::Rename { new_name: new_value },
                InputState::Create { .. } => self.input_state = InputState::Create { name: new_value },
            },
            FileTransferUIMessage::RenameItem => {
                if let (InputState::Rename { new_name }, Some(selected)) = (&self.input_state, &self.selected) {
                    let mut path = self.current_directory.directory_path.clone();
                    path.push(&selected.name);

                    let mut new_path = self.current_directory.directory_path.clone();
                    new_path.push(new_name);
                    self.file_transfer_ui.rename_item(path, new_path);
                    let _ = self.update(FileTransferUIMessage::ChangeDirectory(
                        self.current_directory.directory_path.clone(),
                    ));
                }
            }
        }

        Command::none()
    }

    fn view(&self) -> iced_core::Element<'_, Self::Message, Self::Theme, Self::Renderer> {
        let mut content = column!();

        let buttons = row![
            self.open_directory_button(),
            self.create_directory_button(),
            self.download_button(),
            self.delete_button(),
            self.rename_button(),
            self.compression_checkbox(),
        ]
        .spacing(10)
        .padding(10)
        .align_items(Alignment::Start);

        content = content.push(buttons);

        if let FileTransferState::Ongoing { progress } = self.file_transfer_progress {
            content = content.push(row!(progress_bar(0.0..=100.0, progress).style(GreenProgressBar)).padding(10))
        };

        content = match &self.input_state {
            InputState::Invisible => content,
            InputState::Rename { new_name: name } | InputState::Create { name } => content.push(
                row!(text_input("File name...", name)
                    .on_input(FileTransferUIMessage::InputChanged)
                    .padding(8)
                    .size(12))
                .spacing(10),
            ),
        };

        content = content.push(
            column![row![self.list_drives(), self.list_entries()].spacing(10)]
                .spacing(20)
                .padding(8)
                .width(Length::Fill),
        );

        container(content).into()
    }
}
