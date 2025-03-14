use iced::widget::{
    Button, Column, Scrollable, button, checkbox, column, container, progress_bar, row, scrollable, text, text_input,
};
use iced::{Task, Theme};
use iced_core::Length;
use iced_winit::runtime::Program;
use ironvnc_softbuffer::{FileTransferUiSettings, RemoteDrive, RemoteItem, RemoteItemType};
use time::UtcOffset;
use time::macros::format_description;
use tracing::warn;

use crate::custom_elements::{green_progress_bar, selected_button};

const PARENT_DIR_NAME: &str = "..";
const OPEN_DIRECTORY_BUTTON_TEXT: &str = "Open Directory";
const CREATE_BUTTON_TEXT: &str = "Create Directory";
const DOWNLOAD_BUTTON_TEXT: &str = "Download";
const DELETE_BUTTON_TEXT: &str = "Delete";
const RENAME_BUTTON_TEXT: &str = "Rename";
const CANCEL_BUTTON_TEXT: &str = "Cancel";
const COMPRESSION_CHECKBOX_TEXT: &str = "Compression";

pub trait FileTransferUiMessageSender {
    fn open_drive(&self, drive: char);
    fn change_directory(&self, parent: String, directory_name: String);
    fn reload_current_directory(&self, directory_path: String);
    fn upload_item(&self, file_path: String, dst_path: String, compression: bool);
    fn download_file(&self, parent: String, file_name: String, file_size: u64, compression: bool);
    fn download_directory(&self, parent: String, directory_name: String, compression: bool);
    fn delete_item(&self, path: String, name: String);
    fn create_directory(&self, parent: String, directory_name: String);
    fn rename_item(&self, path: String, name: String, new_name: String);
    fn cancel_file_transfer(&self);
}

#[derive(Debug, Clone)]
pub enum FileTransferUiMessage {
    OpenDrive(char),
    ChangeDirectory(String),
    ReloadCurrentDirectory,
    Select(RemoteItem),
    UpdateContent(FileTransferUiContent),
    ItemDropped(String),
    DownloadItem(RemoteItem),
    CompressionCheckboxToggled(bool),
    FileTransferStateChanged(FileTransferState),
    DeleteItem(String),
    CreateDirectory,
    RenameItem,
    ChangeInputState(InputState),
    InputChanged(String),
    CancelFileTransfer,
    SetSettings(FileTransferUiSettings),
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileTransferState {
    Idle,
    Pending,
    Ongoing { progress: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputState {
    Invisible,
    Rename { new_name: String },
    Create { name: String },
}

#[derive(Debug, Clone)]
pub enum FileTransferUiContent {
    Drives {
        entries: Vec<RemoteDrive>,
    },
    Files {
        directory_path: String,
        entries: Vec<RemoteItem>,
    },
}

pub struct CurrentDirectory {
    directory_path: String,
    entries: Vec<RemoteItem>,
}

impl CurrentDirectory {
    pub fn new() -> Self {
        Self {
            directory_path: String::new(),
            entries: Vec::new(),
        }
    }
}

pub struct FileTransferUi<S: FileTransferUiMessageSender> {
    current_directory: CurrentDirectory,
    drives: Vec<RemoteDrive>,
    selected: Option<RemoteItem>,
    compression: bool,
    file_transfer_progress: FileTransferState,
    input_state: InputState,
    ui_settings: FileTransferUiSettings,
    file_transfer_ui: S,
}

impl<S: FileTransferUiMessageSender> FileTransferUi<S> {
    pub fn new(file_transfer_ui: S) -> Self {
        FileTransferUi {
            current_directory: CurrentDirectory::new(),
            drives: Vec::new(),
            selected: None,
            compression: true,
            file_transfer_progress: FileTransferState::Idle,
            input_state: InputState::Invisible,
            ui_settings: FileTransferUiSettings::default(),
            file_transfer_ui,
        }
    }

    pub fn is_file_transfer_ongoing(&self) -> bool {
        matches!(self.file_transfer_progress, FileTransferState::Ongoing { .. })
    }

    fn list_drives(&self) -> Column<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        column(self.drives.iter().map(|drive| {
            button(text(drive.letter.to_string()).align_x(iced::alignment::Horizontal::Center))
                .on_press(FileTransferUiMessage::OpenDrive(drive.letter))
                .width(40)
                .into()
        }))
        .spacing(10)
        .padding(10)
        .align_x(iced_core::alignment::Horizontal::Center)
    }

    fn list_entries(&self) -> Scrollable<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        scrollable(
            container(
                column(self.current_directory.entries.iter().map(|file_data| {
                    let mut row = row![text(file_data.name.clone()).width(Length::FillPortion(6))];

                    // Conditionally add last modified time column
                    if self.ui_settings.last_modified_time {
                        row = row.push(text(format_file_write_time(file_data)).width(Length::FillPortion(3)));
                    }

                    row = row.push(
                        text(format_file_size(file_data))
                            .align_y(iced_core::alignment::Vertical::Center)
                            .width(Length::FillPortion(1)),
                    );

                    let mut entry: Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> = button(row)
                        .on_press(FileTransferUiMessage::Select(file_data.clone()))
                        .width(Length::Fill);

                    if self.selected.as_ref() == Some(file_data) {
                        entry = entry.style(selected_button);
                    }

                    entry.into()
                }))
                .spacing(5)
                .padding(10)
                .align_x(iced_core::alignment::Horizontal::Left),
            )
            .center_y(Length::Shrink),
        )
    }

    fn open_directory_button(&self) -> Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let mut open_dir_button = button(text(OPEN_DIRECTORY_BUTTON_TEXT)).padding(8);
        if let Some(file_data) = &self.selected {
            if file_data.ty == RemoteItemType::Directory && self.file_transfer_progress == FileTransferState::Idle {
                open_dir_button =
                    open_dir_button.on_press(FileTransferUiMessage::ChangeDirectory(file_data.name.clone()));
            }
        };
        open_dir_button
    }

    fn create_directory_button(&self) -> Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let mut create_button = button(text(CREATE_BUTTON_TEXT)).padding(8);

        if !self.ui_settings.create_remote_directory {
            return create_button;
        }

        if self.file_transfer_progress == FileTransferState::Idle
            && self.selected.is_none()
            && !self.current_directory.directory_path.is_empty()
        {
            match self.input_state {
                InputState::Invisible => {
                    create_button =
                        create_button.on_press(FileTransferUiMessage::ChangeInputState(InputState::Create {
                            name: String::new(),
                        }))
                }
                InputState::Rename { .. } => (),
                InputState::Create { .. } => {
                    create_button = create_button.on_press(FileTransferUiMessage::CreateDirectory)
                }
            }
        };
        create_button
    }

    fn download_button(&self) -> Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let mut download_button = button(text(DOWNLOAD_BUTTON_TEXT)).padding(8);

        if !self.ui_settings.download_file {
            return download_button;
        }

        if let Some(file_data) = &self.selected {
            if !self.ui_settings.download_directory && file_data.ty == RemoteItemType::Directory {
                return download_button;
            }

            if file_data.name != PARENT_DIR_NAME
                && self.file_transfer_progress == FileTransferState::Idle
                && self.input_state == InputState::Invisible
            {
                download_button = download_button.on_press(FileTransferUiMessage::DownloadItem(file_data.clone()));
            }
        }
        download_button
    }

    fn delete_button(&self) -> Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let mut delete_button = button(text(DELETE_BUTTON_TEXT)).padding(8);

        if !self.ui_settings.delete_remote_directory {
            return delete_button;
        }

        if let Some(file_data) = &self.selected {
            if file_data.name != PARENT_DIR_NAME
                && self.file_transfer_progress == FileTransferState::Idle
                && self.input_state == InputState::Invisible
            {
                delete_button = delete_button.on_press(FileTransferUiMessage::DeleteItem(file_data.name.clone()));
            }
        }
        delete_button
    }

    fn rename_button(&self) -> Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let mut rename_button = button(text(RENAME_BUTTON_TEXT)).padding(8);

        if !self.ui_settings.rename_remote_directory {
            return rename_button;
        }

        if let Some(file_data) = &self.selected {
            if self.file_transfer_progress == FileTransferState::Idle && file_data.name != PARENT_DIR_NAME {
                match self.input_state {
                    InputState::Invisible => {
                        rename_button =
                            rename_button.on_press(FileTransferUiMessage::ChangeInputState(InputState::Rename {
                                new_name: String::new(),
                            }))
                    }
                    InputState::Rename { .. } => {
                        rename_button = rename_button.on_press(FileTransferUiMessage::RenameItem)
                    }
                    InputState::Create { .. } => (),
                }
            }
        };
        rename_button
    }

    fn cancel_transfer_button(&self) -> Button<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let cancel_button = button(text(CANCEL_BUTTON_TEXT));

        if !self.ui_settings.cancel_transfer {
            return cancel_button;
        }

        cancel_button.on_press(FileTransferUiMessage::CancelFileTransfer)
    }

    fn compression_checkbox(&self) -> Column<'_, FileTransferUiMessage, Theme, iced_tiny_skia::Renderer> {
        let mut checkbox = checkbox(COMPRESSION_CHECKBOX_TEXT, self.compression);
        if self.ui_settings.compression {
            checkbox = checkbox.on_toggle(FileTransferUiMessage::CompressionCheckboxToggled)
        }

        column!(checkbox)
            .padding(8)
            .align_x(iced::alignment::Horizontal::Center)
    }
}

impl<S: FileTransferUiMessageSender> Program for FileTransferUi<S> {
    type Renderer = iced_tiny_skia::Renderer;
    type Theme = Theme;
    type Message = FileTransferUiMessage;

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            FileTransferUiMessage::OpenDrive(drive) => {
                self.selected = None;
                self.input_state = InputState::Invisible;
                self.file_transfer_ui.open_drive(drive);
            }
            FileTransferUiMessage::ChangeDirectory(name) => {
                self.selected = None;
                self.input_state = InputState::Invisible;
                self.file_transfer_ui
                    .change_directory(self.current_directory.directory_path.clone(), name);
            }
            FileTransferUiMessage::ReloadCurrentDirectory => {
                self.selected = None;
                self.input_state = InputState::Invisible;
                self.file_transfer_ui
                    .reload_current_directory(self.current_directory.directory_path.clone());
            }
            FileTransferUiMessage::Select(file_data) => {
                self.selected = Some(file_data);

                // if user selects another item it's not obvious which one he wants to rename,
                // so we're just canceling this operation
                if let InputState::Rename { .. } = self.input_state {
                    self.input_state = InputState::Invisible;
                }
            }
            FileTransferUiMessage::UpdateContent(content) => match content {
                FileTransferUiContent::Drives { entries } => {
                    self.drives = entries;
                }
                FileTransferUiContent::Files {
                    directory_path,
                    entries,
                } => {
                    self.current_directory.directory_path = directory_path;
                    self.current_directory.entries = entries;
                }
            },
            FileTransferUiMessage::ItemDropped(path) => {
                if self.ui_settings.upload_file {
                    if !self.current_directory.directory_path.is_empty() {
                        if self.file_transfer_progress == FileTransferState::Idle {
                            self.file_transfer_progress = FileTransferState::Pending;
                            self.file_transfer_ui.upload_item(
                                path,
                                self.current_directory.directory_path.clone(),
                                self.compression,
                            );
                        } else {
                            warn!("File transfer is in progress. Wait until it completes");
                        }
                    } else {
                        warn!("Before sending the file to the server, select the directory where you want to save it");
                    }
                } else {
                    warn!("File upload is not supported");
                }
            }
            FileTransferUiMessage::DownloadItem(item) => {
                self.file_transfer_progress = FileTransferState::Pending;

                let parent = self.current_directory.directory_path.clone();
                match item.ty {
                    RemoteItemType::Directory => {
                        self.file_transfer_ui
                            .download_directory(parent, item.name, self.compression)
                    }
                    RemoteItemType::File => {
                        if let Some(size) = item.size {
                            self.file_transfer_ui
                                .download_file(parent, item.name, size, self.compression)
                        } else {
                            warn!("Cannot download a file with an unknown size")
                        }
                    }
                }
            }
            FileTransferUiMessage::CompressionCheckboxToggled(value) => self.compression = value,
            FileTransferUiMessage::FileTransferStateChanged(state) => {
                if let FileTransferState::Idle = state {
                    let _ = self.update(FileTransferUiMessage::ReloadCurrentDirectory);
                }
                self.file_transfer_progress = state;
            }
            FileTransferUiMessage::DeleteItem(file_name) => {
                let path = self.current_directory.directory_path.clone();

                self.file_transfer_ui.delete_item(path, file_name);
                let _ = self.update(FileTransferUiMessage::ReloadCurrentDirectory);
            }
            FileTransferUiMessage::CreateDirectory => {
                if let InputState::Create { name } = &self.input_state {
                    let parent = self.current_directory.directory_path.clone();

                    self.file_transfer_ui.create_directory(parent, name.to_owned());
                    let _ = self.update(FileTransferUiMessage::ReloadCurrentDirectory);
                }
            }
            FileTransferUiMessage::ChangeInputState(new_state) => self.input_state = new_state,
            FileTransferUiMessage::InputChanged(new_value) => match &self.input_state {
                InputState::Invisible => {}
                InputState::Rename { .. } => self.input_state = InputState::Rename { new_name: new_value },
                InputState::Create { .. } => self.input_state = InputState::Create { name: new_value },
            },
            FileTransferUiMessage::RenameItem => {
                if let (InputState::Rename { new_name }, Some(selected)) = (&self.input_state, &self.selected) {
                    let path = self.current_directory.directory_path.clone();

                    self.file_transfer_ui
                        .rename_item(path, selected.name.clone(), new_name.to_owned());
                    let _ = self.update(FileTransferUiMessage::ReloadCurrentDirectory);
                }
            }
            FileTransferUiMessage::SetSettings(settings) => {
                self.ui_settings = settings;
            }
            FileTransferUiMessage::CancelFileTransfer => {
                self.file_transfer_ui.cancel_file_transfer();
            }
        }

        Task::none()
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
        .align_y(iced::alignment::Vertical::Top);

        content = content.push(buttons);

        if let FileTransferState::Ongoing { progress } = self.file_transfer_progress {
            content = content.push(
                row!(
                    progress_bar(0.0..=100.0, progress).style(green_progress_bar),
                    self.cancel_transfer_button()
                )
                .spacing(10)
                .padding(10),
            )
        };

        content = match &self.input_state {
            InputState::Invisible => content,
            InputState::Rename { new_name: name } | InputState::Create { name } => content.push(
                row!(
                    text_input("File name...", name)
                        .on_input(FileTransferUiMessage::InputChanged)
                        .padding(8)
                        .size(12)
                )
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

pub fn format_file_size(item: &RemoteItem) -> String {
    const SIZE_UNITS: [&str; 3] = ["KB", "MB", "GB"];

    if item.ty != RemoteItemType::File {
        return String::default();
    }

    let Some(size) = item.size else {
        return String::default();
    };

    let mut size = (size + 1023) / 1024;
    let mut unit = SIZE_UNITS[0];

    for size_unit in SIZE_UNITS.iter().skip(1) {
        if size < 1024 {
            break;
        }
        size = (size + 1023) / 1024;
        unit = size_unit;
    }

    format!("{} {}", size, unit)
}

pub fn format_file_write_time(item: &RemoteItem) -> String {
    if let Some(write_time) = item.write_time {
        // If unable to get UTC offset from the system, fallback to no UTC offset.
        let write_time = write_time.to_offset(UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC));
        let date_format = format_description!(
            "[month padding:none]/[day padding:none]/[year] [hour padding:none repr:12]:[minute] [period]"
        );

        write_time
            .format(date_format)
            .expect("failed to format file's write time")
    } else {
        String::default()
    }
}
