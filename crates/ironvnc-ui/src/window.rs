use std::sync::Arc;

use iced_core::mouse::Cursor;
use iced_core::renderer::Style;
use iced_core::{Color, Size};
use iced_tiny_skia::graphics::{Compositor, Viewport};
use iced_tiny_skia::window::{Compositor as TinySkiaCompositor, Surface};
use iced_tiny_skia::Renderer as TinySkiaRenderer;
use iced_winit::runtime::program::State;
use iced_winit::runtime::{Debug, Program};
use iced_winit::winit::dpi::PhysicalPosition;
use iced_winit::winit::event::WindowEvent;
use iced_winit::winit::keyboard::ModifiersState;
use iced_winit::winit::window::{Window, WindowId};

pub struct IcedWindow<P>
where
    P: Program + 'static,
{
    pub state: State<P>,
    compositor: TinySkiaCompositor,
    renderer: P::Renderer,
    surface: Surface,
    window: Arc<Window>,
    debug: Debug,
    cursor_position: Option<PhysicalPosition<f64>>,
    theme: P::Theme,
    background_color: Color,
}

impl<P: Program<Renderer = TinySkiaRenderer>> IcedWindow<P> {
    pub fn new(application: P, theme: P::Theme, window: Window, background_color: Color) -> anyhow::Result<Self> {
        let physical_size = window.inner_size();
        let viewport = Viewport::with_physical_size(
            Size::new(physical_size.width, physical_size.height),
            window.scale_factor(),
        );

        let window = Arc::new(window);

        let mut compositor =
            iced_tiny_skia::window::compositor::new(iced_tiny_skia::Settings::default(), Arc::clone(&window));

        let surface = compositor.create_surface(Arc::clone(&window), physical_size.width, physical_size.height);
        let mut renderer = compositor.create_renderer();

        let mut debug = Debug::new();
        let state = State::new(application, viewport.logical_size(), &mut renderer, &mut debug);

        Ok(Self {
            state,
            surface,
            renderer,
            compositor,
            window,
            debug,
            cursor_position: None,
            theme,
            background_color,
        })
    }

    pub fn window_id(&self) -> WindowId {
        self.window.id()
    }

    pub fn application_view(&self) -> &P {
        self.state.program()
    }

    fn viewport(&self) -> Viewport {
        let physical_size = self.window.inner_size();
        Viewport::with_physical_size(
            Size::new(physical_size.width, physical_size.height),
            self.window.scale_factor(),
        )
    }

    pub fn redraw(&mut self) -> anyhow::Result<()> {
        let viewport = self.viewport();
        let physical_size = viewport.physical_size();

        if physical_size.width != 0 && physical_size.height != 0 {
            self.compositor.present(
                &mut self.renderer,
                &mut self.surface,
                &viewport,
                self.background_color,
                &self.debug.overlay(),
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

        if let WindowEvent::Resized(resized) = event {
            if resized.width != 0 && resized.height != 0 {
                self.compositor
                    .configure_surface(&mut self.surface, resized.width, resized.height);
            }
        }

        if let Some(event) =
            iced_winit::conversion::window_event(event, self.window.scale_factor(), ModifiersState::default())
        {
            self.state.queue_event(event);
        }

        Ok(())
    }

    pub fn update(&mut self) -> anyhow::Result<()> {
        if !self.state.is_queue_empty() {
            let viewport = self.viewport();

            let cursor_position = self
                .cursor_position
                .map(|p| iced_winit::conversion::cursor_position(p, viewport.scale_factor()))
                .map(Cursor::Available)
                .unwrap_or(Cursor::Unavailable);

            let style = Style {
                text_color: Color::WHITE,
            };

            let _ = self.state.update(
                viewport.logical_size(),
                cursor_position,
                &mut self.renderer,
                &self.theme,
                &style,
                &mut iced_core::clipboard::Null,
                &mut self.debug,
            );

            self.window.request_redraw();
        }

        Ok(())
    }

    pub fn queue_message(&mut self, message: P::Message) {
        self.state.queue_message(message);
    }
}
