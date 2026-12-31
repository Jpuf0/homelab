//! bench: find the fastest models and settings, without fiddling for ages.
//!
//! - `main.rs`     the screens, and what each key does
//! - `settings.rs` which settings you can tune, and the values to try. Easy to change!
//! - `server.rs`   talks to llama-server: list, load and unload models
//! - `runner.rs`   runs the tests in the background, with llama.cpp's llama-bench
//! - `quiz.rs`     asks a model questions and marks the answers
//! - `questions.rs` the quiz questions. Add your own!
//! - `results.rs`  works out what's fastest, and saves results
//! - `demo.rs`     made-up numbers, for working on the design (`bench --demo`)
//! - `ui.rs`       everything about how it looks

mod demo;
mod questions;
mod quiz;
mod results;
mod runner;
mod server;
mod settings;
mod ui;

use std::{collections::HashMap, time::Duration};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};

use results::Saved;
use runner::{Kind, Plan, Run};
use server::{Model, Server};
use settings::Choice;

pub struct App {
    pub screen: Screen,
    pub models: Vec<Model>,
    /// The newest results for each model
    pub saved: HashMap<String, Saved>,
    /// Which model is highlighted
    pub selected: usize,
    /// Shown at the bottom of the models screen when something's wrong
    pub message: String,
    demo: bool,
}

pub enum Screen {
    Models,
    Tune(Tune),
    Running(Run),
}

/// Picking which settings to try.
pub struct Tune {
    pub model: Model,
    pub choices: Vec<Choice>,
    pub row: usize,
    pub column: usize,
}

fn main() -> std::io::Result<()> {
    let demo = std::env::args().any(|arg| arg == "--demo");
    let mut app = App {
        screen: Screen::Models,
        models: vec![],
        saved: HashMap::new(),
        selected: 0,
        message: String::new(),
        demo,
    };
    app.refresh();

    let mut terminal = ratatui::init();
    let result = loop {
        if let Err(error) = terminal.draw(|frame| ui::draw(frame, &app)) {
            break Err(error);
        }
        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && app.key(key.code)
        {
            break Ok(());
        }
    };
    ratatui::restore();
    result
}

impl App {
    /// Load the list of models and past results.
    fn refresh(&mut self) {
        if self.demo {
            (self.models, self.saved) = (demo::models(), demo::saved());
            return;
        }
        self.saved = results::load();
        match Server::new().models() {
            Ok(models) => self.models = models,
            Err(error) => self.message = error,
        }
        self.selected = self.selected.min(self.models.len().saturating_sub(1));
    }

    /// Handle a key press. Returns true to quit.
    fn key(&mut self, key: KeyCode) -> bool {
        match &mut self.screen {
            Screen::Models => return self.models_key(key),
            Screen::Tune(tune) => match key {
                KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::Models,
                KeyCode::Enter if settings::combinations(&tune.choices) > 1 => {
                    let plan = Plan::new(&tune.model, Kind::Tune, &tune.choices);
                    self.start(plan);
                }
                _ => tune.key(key),
            },
            Screen::Running(run) => {
                if run.finished() {
                    if matches!(key, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                        self.screen = Screen::Models;
                        self.refresh();
                    }
                } else if matches!(key, KeyCode::Esc | KeyCode::Char('q')) {
                    run.cancel();
                }
            }
        }
        false
    }

    fn models_key(&mut self, key: KeyCode) -> bool {
        self.message.clear();
        match key {
            KeyCode::Char('q') | KeyCode::Esc => return true,
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down if self.selected + 1 < self.models.len() => self.selected += 1,
            KeyCode::Char('r') => self.refresh(),
            KeyCode::Enter | KeyCode::Char('t' | 'a') => {
                let Some(model) = self.models.get(self.selected).cloned() else { return false };
                if model.status == "downloading" {
                    self.message = format!("{} is still downloading", model.name);
                } else if key == KeyCode::Enter {
                    self.start(Plan::new(&model, Kind::Speed, &[]));
                } else if key == KeyCode::Char('a') {
                    self.start(Plan::new(&model, Kind::Quiz, &[]));
                } else {
                    let choices = settings::choices(&model.settings);
                    self.screen = Screen::Tune(Tune { model, choices, row: 0, column: 0 });
                }
            }
            _ => {}
        }
        false
    }

    fn start(&mut self, plan: Plan) {
        self.screen = Screen::Running(if self.demo { demo::run(plan) } else { Run::start(plan) });
    }
}

impl Tune {
    fn key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up => self.row = self.row.saturating_sub(1),
            KeyCode::Down => self.row = (self.row + 1).min(self.choices.len() - 1),
            KeyCode::Left => self.column = self.column.saturating_sub(1),
            KeyCode::Right => self.column += 1,
            _ => {}
        }
        let choice = &mut self.choices[self.row];
        self.column = self.column.min(choice.values.len() - 1);
        let value = &mut choice.values[self.column];
        if key == KeyCode::Char(' ') && !value.current {
            value.on = !value.on; // the current value always stays on, to compare with
        }
    }
}
