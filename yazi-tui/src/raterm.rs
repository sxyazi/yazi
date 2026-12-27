use std::{io, ops::Deref};

use anyhow::Result;
use ratatui_core::{backend::Backend, buffer::{Buffer, CellDiffOption}, terminal::{Frame, Terminal}};
use tokio::task::JoinHandle;
use yazi_config::YAZI;
use yazi_emulator::EMULATOR;
use yazi_macro::{emit, relay, writef};
use yazi_shim::cell::SyncCell;
use yazi_term::{TERM, event::{Event, KeyEventKind}, stream::EventStream};
use yazi_tty::{TTY, TtyWriter, sequence::{DisableBracketedPaste, DisableClipboard, DisableColorSchemeUpdates, DisableDrag, DisableDrop, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste, EnableClipboard, EnableColorSchemeUpdates, EnableDrag, EnableDrop, EnableFocusChange, EnableMouseCapture, EnterAlternateScreen, If, LeaveAlternateScreen, PopKeyboardFlags, PushKeyboardFlags, RestoreCursorStyle, SetTitle, ShowCursor}};

use crate::{RatermBackend, RatermOption, RatermState};

pub static STATE: SyncCell<RatermState> = SyncCell::new(RatermState::default());

pub struct Raterm {
	inner:       Terminal<RatermBackend<TtyWriter<'static>>>,
	_stream:     EventStream,
	forwarder:   JoinHandle<()>,
	last_buffer: Buffer,
}

impl Deref for Raterm {
	type Target = Terminal<RatermBackend<TtyWriter<'static>>>;

	fn deref(&self) -> &Self::Target { &self.inner }
}

impl Drop for Raterm {
	fn drop(&mut self) {
		self.forwarder.abort();
		Self::stop();
	}
}

impl Raterm {
	pub fn start() -> Result<Self> {
		EMULATOR.start()?;

		let opt = RatermOption::default();
		STATE.set(RatermState::new(&opt));

		let mut stream = EventStream::from(&*TERM);
		writef!(
			TTY.writer(),
			"{EnterAlternateScreen}{EnableBracketedPaste}{EnableClipboard}{EnableFocusChange}{EnableColorSchemeUpdates}{}{}{}{}",
			PushKeyboardFlags::DISAMBIGUATE_ESCAPE_CODES
				| PushKeyboardFlags::REPORT_ALTERNATE_KEYS
				| PushKeyboardFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
				| PushKeyboardFlags::REPORT_ASSOCIATED_TEXT,
			EnableDrag,
			EnableDrop(&["text/uri-list"]),
			If(opt.mouse, EnableMouseCapture),
		)?;

		let mut inner = Terminal::new(RatermBackend::new(TTY.writer()))?;
		inner.hide_cursor()?;
		inner.clear()?;
		inner.flush()?;

		Ok(Self {
			inner,
			forwarder: Self::spawn(&mut stream),
			_stream: stream,
			last_buffer: Default::default(),
		})
	}

	pub fn stop() {
		let state = STATE.get();
		if !state.started {
			return EMULATOR.stop();
		}

		_ = writef!(
			TTY.writer(),
			"{}{PopKeyboardFlags}{DisableDrop}{DisableDrag}{}{}{DisableColorSchemeUpdates}{DisableFocusChange}{DisableClipboard}{DisableBracketedPaste}{ShowCursor}{LeaveAlternateScreen}",
			If(state.mouse, DisableMouseCapture),
			RestoreCursorStyle { blink: EMULATOR.cursor_blink.get(), shape: EMULATOR.cursor_shape.get() },
			If(state.title, SetTitle("")),
		);

		STATE.set(RatermState::default());
		EMULATOR.stop();
	}

	fn spawn(stream: &mut EventStream) -> JoinHandle<()> {
		let mut rx = stream.take().unwrap();
		tokio::spawn(async move {
			loop {
				match rx.recv().await {
					Some(Ok(event)) => match event {
						Event::Key(key) if key.kind == KeyEventKind::Release => continue,
						Event::Mouse(mouse) if !YAZI.mgr.mouse_events.get().contains(mouse.kind.into()) => {
							continue;
						}
						_ => yazi_shared::event::Event::Term(event).emit(),
					},
					Some(Err(_)) => {
						emit!(Call(relay!(app:quit)));
						break;
					}
					None => break,
				}
			}
		})
	}

	pub fn draw(&mut self, f: impl FnOnce(&mut Frame) -> bool) -> io::Result<()> {
		self.inner.autoresize()?;
		self.draw_inner(true, f)
	}

	pub fn draw_partial(&mut self, f: impl FnOnce(&mut Frame) -> bool) -> io::Result<()> {
		self.inner.current_buffer_mut().content.clone_from(&self.last_buffer.content);
		self.draw_inner(false, f)
	}

	fn draw_inner(&mut self, full: bool, f: impl FnOnce(&mut Frame) -> bool) -> io::Result<()> {
		let forced = f(&mut self.inner.get_frame());
		self.inner.flush()?;
		self.inner.hide_cursor()?;
		self.inner.backend_mut().flush()?;

		let buffer = self.inner.current_buffer_mut();
		if forced {
			for cell in &mut buffer.content {
				cell.diff_option = CellDiffOption::None;
			}
		}

		if full {
			self.last_buffer.area = buffer.area;
			self.last_buffer.content.clone_from(&buffer.content);
		}

		self.inner.swap_buffers();
		Ok(())
	}

	pub fn can_partial(&mut self) -> bool {
		self.inner.autoresize().is_ok() && self.last_buffer.area == self.inner.current_buffer_mut().area
	}
}
