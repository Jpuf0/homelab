//! Everything about how it looks.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Cell, Paragraph, Row, Table, TableState, Wrap},
};

use crate::{
    App, Screen, Tune,
    questions::QUESTIONS,
    quiz::Answer,
    results::{Fit, READ_TOKENS, Speed, WRITE_TOKENS},
    runner::{Kind, LONG_CHAT, Run, Status},
    settings,
};

const ACCENT: Color = Color::Magenta;

pub fn draw(frame: &mut Frame, app: &App) {
    let [main, keys] =
        Layout::vertical([Constraint::Min(5), Constraint::Length(1)]).areas(frame.area());
    let help = match &app.screen {
        Screen::Models => {
            draw_models(frame, main, app);
            "↑↓ choose   Enter test speed   a test answers   t tune settings   r refresh   q quit"
        }
        Screen::Tune(tune) => {
            draw_tune(frame, main, tune);
            "↑↓←→ move   Space on/off   Enter start   Esc back"
        }
        Screen::Running(run) => {
            if run.plan.kind == Kind::Quiz {
                draw_quiz(frame, main, run);
            } else {
                draw_run(frame, main, run);
            }
            if run.finished() { "Enter back to your models" } else { "Esc stop" }
        }
    };
    frame.render_widget(Line::from(format!(" {help}")).fg(Color::DarkGray), keys);
}

fn draw_models(frame: &mut Frame, area: Rect, app: &App) {
    let [list, notes] = Layout::vertical([Constraint::Min(5), Constraint::Length(5)]).areas(area);

    let speeds = app.saved.values().filter_map(|saved| saved.speed.as_ref());
    let quickest = speeds.map(|test| test.speed.reply_time()).fold(f64::MAX, f64::min);
    let quizzes = app.saved.values().filter_map(|saved| saved.quiz.as_ref());
    let smartest = quizzes.map(|quiz| quiz.right).max().unwrap_or(0);
    let rows = app.models.iter().map(|model| {
        let mut cells = vec![Cell::from(""); 8];
        cells[0] = Cell::from(model.short_name().to_string()).bold();
        let saved = app.saved.get(&model.name);
        if let Some(test) = saved.and_then(|saved| saved.speed.as_ref()) {
            let [read, write, reply] = speed_cells(&test.speed, quickest);
            cells[1] = Cell::from(format!("{:.0}GB", test.size_gb));
            cells[2] = read;
            cells[3] = write;
            cells[4] = Cell::from(format!("{:.1} tok/s", test.speed.write_long));
            cells[5] = reply;
        }
        if let Some(quiz) = saved.and_then(|saved| saved.quiz.as_ref()) {
            let color = if quiz.right == smartest { Color::Green } else { Color::Reset };
            cells[6] = Cell::from(format!("{}/{}", quiz.right, quiz.total)).fg(color).bold();
        }
        let tested = match saved {
            Some(saved) => saved.date.clone(),
            None if model.status == "downloading" => "downloading".into(),
            None => "not tested".into(),
        };
        cells[7] = Cell::from(tested).fg(Color::DarkGray);
        Row::new(cells)
    });
    let titles = ["MODEL", "SIZE", "READING", "WRITING", "LONG CHAT", "REPLY", "QUIZ", "TESTED"];
    let widths = [
        Constraint::Fill(1),
        Constraint::Length(5),
        Constraint::Length(11),
        Constraint::Length(11),
        Constraint::Length(11),
        Constraint::Length(6),
        Constraint::Length(5),
        Constraint::Length(12),
    ];
    let table = Table::new(rows, widths)
        .header(Row::new(titles).fg(ACCENT))
        .column_spacing(2)
        .row_highlight_style(Style::new().bg(Color::DarkGray))
        .block(panel("Models"));
    let mut state = TableState::new().with_selected(app.selected);
    frame.render_stateful_widget(table, list, &mut state);

    let text = if app.message.is_empty() {
        Text::from(format!(
            "REPLY is how long it takes to read {READ_TOKENS} tokens and write {WRITE_TOKENS}, so lower is better.\n\
             LONG CHAT is writing speed with {LONG_CHAT} tokens already in the chat.\n\
             QUIZ is how many of the {} questions it got right.",
            QUESTIONS.len()
        ))
    } else {
        Text::from(app.message.as_str()).yellow()
    };
    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }).block(panel("")), notes);
}

fn draw_tune(frame: &mut Frame, area: Rect, tune: &Tune) {
    let mut lines = vec![];
    for (row, choice) in tune.choices.iter().enumerate() {
        let selected = row == tune.row;
        let name = format!(" {:<14}", choice.name);
        let mut line = vec![if selected { name.fg(ACCENT).bold() } else { name.into() }];
        for (column, value) in choice.values.iter().enumerate() {
            let tick = if value.on { "[x]" } else { "[ ]" };
            let now = if value.current { " (now)" } else { "" };
            let mut text = Span::from(format!(" {tick} {}{now} ", value.text));
            text = text.fg(if value.on { Color::Green } else { Color::DarkGray });
            if selected && column == tune.column {
                text = text.reversed();
            }
            line.push(text);
        }
        lines.push(Line::from(line));
    }
    lines.push(Line::default());
    lines.push(Line::from(format!(" {}", tune.choices[tune.row].help)));
    lines.push(Line::default());
    let count = settings::combinations(&tune.choices);
    let text = match count {
        1 => " Turn on at least one more value to compare.".to_string(),
        _ => format!(" That's {count} combinations to try."),
    };
    lines.push(Line::from(text).fg(if count > 12 { Color::Yellow } else { Color::Green }));

    let title = format!("Tune {}", tune.model.short_name());
    frame.render_widget(Paragraph::new(lines).block(panel(&title)), area);
}

fn draw_run(frame: &mut Frame, area: Rect, run: &Run) {
    let status = run.status();
    let [top, table_area, bottom] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(5), Constraint::Length(11)])
            .areas(area);

    draw_progress(frame, top, run, &status);

    // Quickest first
    let mut results = status.rows.clone();
    results.sort_by(|a, b| a.speed.reply_time().total_cmp(&b.speed.reply_time()));
    let fitting = results.iter().filter(|row| row.fit != Fit::No);
    let quickest = fitting.map(|row| row.speed.reply_time()).fold(f64::MAX, f64::min);
    let speed_test = run.plan.kind == Kind::Speed;
    let rows = results.iter().map(|row| {
        let mut cells: Vec<Cell> = row.values.iter().map(|v| Cell::from(v.clone())).collect();
        cells.extend(speed_cells(&row.speed, quickest));
        let note = match row {
            _ if speed_test && row.speed.write_long == 0.0 => "long chat still to go".into(),
            _ if speed_test => format!("{:.1} tok/s in a long chat", row.speed.write_long),
            row if row.fit == Fit::No => "too big for its context size".into(),
            row if row.current => "what you use now".into(),
            row if row.fit == Fit::Unknown => "might not fit".into(),
            _ => String::new(),
        };
        cells.push(Cell::from(note).fg(if row.fit != Fit::No {
            Color::Cyan
        } else {
            Color::Yellow
        }));
        Row::new(cells)
    });
    let names = run.plan.names();
    let mut titles: Vec<String> = names.iter().map(|name| name.to_uppercase()).collect();
    titles.extend(["READING", "WRITING", "REPLY", ""].map(String::from));
    let mut widths: Vec<Constraint> =
        names.iter().map(|name| Constraint::Length(name.len().max(6) as u16)).collect();
    widths.extend([14, 11, 6].map(Constraint::Length));
    widths.push(Constraint::Fill(1));
    let table = Table::new(rows, widths)
        .header(Row::new(titles).fg(ACCENT))
        .column_spacing(2)
        .block(panel("Results"));
    frame.render_widget(table, table_area);

    draw_outcome(frame, bottom, &status);
}

fn draw_quiz(frame: &mut Frame, area: Rect, run: &Run) {
    let status = run.status();
    let [top, middle, bottom] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(5), Constraint::Length(5)])
            .areas(area);
    draw_progress(frame, top, run, &status);
    draw_outcome(frame, bottom, &status);

    // One line of ticks and crosses for each topic
    let mut lines: Vec<Line> = vec![];
    let questions = || QUESTIONS.iter().zip(&status.answers);
    let mut topics: Vec<&str> = QUESTIONS.iter().map(|question| question.topic).collect();
    topics.dedup();
    for topic in topics {
        let mut line = vec![format!(" {topic:<10}").bold()];
        line.extend(questions().filter(|(q, _)| q.topic == topic).map(
            |(_, answer)| match answer {
                Answer::Waiting => "· ".fg(Color::DarkGray),
                Answer::Thinking => "? ".fg(Color::Yellow),
                Answer::Marked { right: true, .. } => "✓ ".fg(Color::Green),
                Answer::Marked { right: false, .. } => "✗ ".fg(Color::LightRed),
            },
        ));
        lines.push(Line::from(line));
    }

    // Then what it got wrong
    lines.push(Line::default());
    for (question, answer) in questions() {
        if let Answer::Marked { right: false, given, .. } = answer {
            let said = if given.is_empty() { "never gave an answer" } else { given };
            lines.push(Line::from(vec![
                format!(" {:<28}", question.about).into(),
                format!("said {said}").fg(Color::LightRed),
                format!("   should be {}", question.answers[0]).fg(Color::Green),
            ]));
        }
    }
    frame.render_widget(Paragraph::new(lines).block(panel("Answers")), middle);
}

/// What it's doing, how long it's taken, and how hot the GPUs have got.
fn draw_progress(frame: &mut Frame, area: Rect, run: &Run, status: &Status) {
    let seconds = status.took.unwrap_or_else(|| status.started.elapsed()).as_secs();
    let (doing, color) = match &status.outcome {
        None => (status.doing.as_str(), Color::Yellow),
        Some(Ok(_)) => ("Finished", Color::Green),
        Some(Err(_)) => ("Didn't finish", Color::LightRed),
    };
    let line = Line::from(vec![
        doing.fg(color).bold(),
        format!("   {}m {:02}s", seconds / 60, seconds % 60).into(),
        format!("   hottest GPU {}°C", status.hottest).into(),
    ]);
    let action = match run.plan.kind {
        Kind::Speed => "Testing",
        Kind::Tune => "Tuning",
        Kind::Quiz => "Quizzing",
    };
    let title = format!("{action} {}", run.plan.model.short_name());
    frame.render_widget(Paragraph::new(line).block(panel(&title)), area);
}

/// What happened, once it's finished.
fn draw_outcome(frame: &mut Frame, area: Rect, status: &Status) {
    let text = match &status.outcome {
        None => Text::from("Best not to chat with a model while this runs.").fg(Color::DarkGray),
        Some(Ok(text)) => Text::from(text.as_str()),
        Some(Err(text)) => Text::from(text.as_str()).yellow(),
    };
    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }).block(panel("")), area);
}

/// Reading speed, writing speed, and time for a typical reply. The quickest is green.
fn speed_cells(speed: &Speed, quickest: f64) -> [Cell<'static>; 3] {
    let time = speed.reply_time();
    let color = if time <= quickest { Color::Green } else { Color::Reset };
    [
        Cell::from(format!("{:.0} tok/s", speed.read)),
        Cell::from(format!("{:.1} tok/s", speed.write)),
        Cell::from(format!("{time:.1}s")).fg(color).bold(),
    ]
}

fn panel(title: &str) -> Block<'_> {
    let block = Block::bordered().border_style(Style::new().fg(Color::DarkGray));
    if title.is_empty() { block } else { block.title(format!(" {title} ").fg(ACCENT).bold()) }
}
