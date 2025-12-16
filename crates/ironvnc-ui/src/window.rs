use std::sync::Arc;
use std::time::Instant;

use iced::window;
use iced_core::mouse::Cursor;
use iced_core::renderer::Style;
use iced_core::{Color, Event, Size};
use iced_tiny_skia::Renderer as TinySkiaRenderer;
use iced_tiny_skia::graphics::{Compositor as _, Viewport};
use iced_tiny_skia::window::{Compositor as TinySkiaCompositor, Surface};
use iced_winit::runtime::UserInterface;
use iced_winit::runtime::user_interface::Cache;
use iced_winit::winit::dpi::PhysicalPosition;
use iced_winit::winit::event::WindowEvent;
use iced_winit::winit::keyboard::ModifiersState;
use iced_winit::winit::window::{Window, WindowId};

use crate::component::Component;

pub struct IcedWindow<P>
where
    P: Component + 'static,
{
    component: P,
    ui_cache: Cache,
    queued_events: Vec<Event>,
    compositor: TinySkiaCompositor,
    renderer: P::Renderer,
    surface: Surface,
    window: Arc<Window>,
    cursor_position: Option<PhysicalPosition<f64>>,
    theme: P::Theme,
    background_color: Color,
}

impl<C: Component<Renderer = TinySkiaRenderer>> IcedWindow<C> {
    pub fn new(program: C, theme: C::Theme, window: Window, background_color: Color) -> anyhow::Result<Self> {
        let physical_size = window.inner_size();

        let window = Arc::new(window);

        let mut compositor =
            iced_tiny_skia::window::compositor::new(iced_tiny_skia::Settings::default(), Arc::clone(&window));

        let surface = compositor.create_surface(Arc::clone(&window), physical_size.width, physical_size.height);
        let renderer = compositor.create_renderer();

        Ok(Self {
            component: program,
            ui_cache: Cache::new(),
            queued_events: Vec::new(),
            surface,
            renderer,
            compositor,
            window,
            cursor_position: None,
            theme,
            background_color,
        })
    }

    pub fn window_id(&self) -> WindowId {
        self.window.id()
    }

    pub fn application_view(&self) -> &C {
        &self.component
    }

    fn viewport(&self) -> Viewport {
        let physical_size = self.window.inner_size();
        #[expect(clippy::as_conversions, reason = "there is no other way to cast from f64 to f32")]
        let scale_factor = self.window.scale_factor() as f32;
        Viewport::with_physical_size(Size::new(physical_size.width, physical_size.height), scale_factor)
    }

    pub fn redraw(&mut self) -> anyhow::Result<()> {
        let viewport = self.viewport();
        let physical_size = viewport.physical_size();

        if physical_size.width != 0 && physical_size.height != 0 {
            let mut user_interface = UserInterface::build(
                self.component.view(),
                viewport.logical_size(),
                core::mem::take(&mut self.ui_cache),
                &mut self.renderer,
            );

            let cursor = cursor_from_cursor_position(self.cursor_position, viewport.scale_factor());

            let style = Style {
                text_color: Color::WHITE,
            };

            // This function returns the state, but we don't need it here.
            let _ = user_interface.update(
                &[Event::Window(window::Event::RedrawRequested(Instant::now()))],
                cursor,
                &mut self.renderer,
                &mut iced_core::clipboard::Null,
                &mut Vec::new(),
            );

            user_interface.draw(&mut self.renderer, &self.theme, &style, cursor);
            self.ui_cache = user_interface.into_cache();

            self.compositor.present(
                &mut self.renderer,
                &mut self.surface,
                &viewport,
                self.background_color,
                || {},
            )?;
        }

        Ok(())
    }

    pub fn process_winit_event(&mut self, event: WindowEvent) -> anyhow::Result<()> {
        if let WindowEvent::RedrawRequested = event {
            self.redraw()?;
            return Ok(());
        }

        if let WindowEvent::CursorMoved { position, .. } = event {
            self.cursor_position = Some(position);
        }

        if let WindowEvent::Resized(resized) = event
            && resized.width != 0
            && resized.height != 0
        {
            self.compositor
                .configure_surface(&mut self.surface, resized.width, resized.height);
        }

        #[expect(clippy::as_conversions, reason = "there is no other way to cast from f64 to f32")]
        let scale_factor = self.window.scale_factor() as f32;
        if let Some(event) = iced_winit::conversion::window_event(event, scale_factor, ModifiersState::default()) {
            self.queued_events.push(event);
        }

        Ok(())
    }

    pub fn update(&mut self) -> anyhow::Result<()> {
        if self.queued_events.is_empty() {
            return Ok(());
        }

        let viewport = self.viewport();

        let cursor = cursor_from_cursor_position(self.cursor_position, viewport.scale_factor());

        let mut user_interface = UserInterface::build(
            self.component.view(),
            viewport.logical_size(),
            core::mem::take(&mut self.ui_cache),
            &mut self.renderer,
        );

        let mut messages = Vec::new();
        // This function returns the state, but we don't need it here.
        let _ = user_interface.update(
            &self.queued_events,
            cursor,
            &mut self.renderer,
            &mut iced_core::clipboard::Null,
            &mut messages,
        );
        self.ui_cache = user_interface.into_cache();

        self.queued_events.clear();

        for message in messages {
            self.component.update(message);
        }

        self.window.request_redraw();

        Ok(())
    }

    pub fn process_message(&mut self, message: C::Message) -> anyhow::Result<()> {
        self.component.update(message);
        self.redraw()
    }
}

fn cursor_from_cursor_position(cursor_position: Option<PhysicalPosition<f64>>, scale_factor: f32) -> Cursor {
    cursor_position
        .map(|p| iced_winit::conversion::cursor_position(p, scale_factor))
        .map(Cursor::Available)
        .unwrap_or(Cursor::Unavailable)
}
