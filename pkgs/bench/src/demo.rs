//! Made-up numbers, so you can work on the design without a GPU rig.

use std::{collections::HashMap, sync::Mutex, thread, time::Duration};

use crate::{
    questions::QUESTIONS,
    quiz::{self, Answer},
    results::{self, Fit, Quiz, Row, Saved, Speed, SpeedTest},
    runner::{Kind, Plan, Run, Status},
    server::Model,
    settings::Settings,
};

pub fn models() -> Vec<Model> {
    let model = |name: &str, status: &str| Model {
        name: name.into(),
        status: status.into(),
        settings: Settings::from([("ubatch-size".into(), "512".into())]),
    };
    vec![
        model("big-model", "loaded"),
        model("someone/Small-Model-GGUF:Q4_K_M", "unloaded"),
        model("someone/New-Model-GGUF:Q6_K", "unloaded"),
        model("someone/Huge-Model-GGUF:Q6_K", "downloading"),
    ]
}

pub fn saved() -> HashMap<String, Saved> {
    let saved = |size_gb, read, write, write_long, right| Saved {
        date: "30 Dec 22:41".into(),
        speed: Some(SpeedTest { size_gb, speed: Speed { read, write, write_long } }),
        quiz: Some(Quiz { right, total: QUESTIONS.len() as u64 }),
    };
    HashMap::from([
        ("big-model".into(), saved(51.8, 430.0, 70.4, 66.1, 24)),
        ("someone/Small-Model-GGUF:Q4_K_M".into(), saved(5.0, 5200.0, 118.0, 104.0, 13)),
    ])
}

/// Pretends to test something, adding a result every second.
pub fn run(plan: Plan) -> Run {
    let run = Run::new(plan.clone());
    let status = run.status.clone();
    thread::spawn(move || {
        status.lock().unwrap().doing = "Loading the model".into();
        thread::sleep(Duration::from_secs(3));
        if plan.kind == Kind::Quiz {
            quiz(&status);
            return;
        }
        for (index, values) in plan.combinations().into_iter().enumerate() {
            thread::sleep(Duration::from_secs(1));
            let speed = Speed {
                read: 430.0 + (index * 70 % 200) as f64,
                write: 70.0 - index as f64,
                write_long: if plan.kind == Kind::Speed { 66.0 } else { 0.0 },
            };
            let mut status = status.lock().unwrap();
            status.doing = "Testing".into();
            status.hottest = 64;
            let current = values == plan.now;
            status.rows.push(Row {
                values,
                speed,
                current,
                fit: if index == 3 { Fit::No } else { Fit::Yes },
            });
        }
        let mut status = status.lock().unwrap();
        status.took = Some(status.started.elapsed());
        status.outcome = Some(Ok(results::verdict(&plan.model.name, &plan.names(), &status.rows)));
    });
    run
}

fn quiz(status: &Mutex<Status>) {
    status.lock().unwrap().doing = "Asking questions".into();
    status.lock().unwrap().answers = vec![Answer::Waiting; QUESTIONS.len()];
    for index in 0..QUESTIONS.len() {
        status.lock().unwrap().answers[index] = Answer::Thinking;
        thread::sleep(Duration::from_millis(300));
        let right = index % 5 != 3;
        let given = if index % 2 == 0 { "" } else { "42" }.to_string();
        status.lock().unwrap().answers[index] = Answer::Marked { right, given, tokens: 900 };
    }
    let mut status = status.lock().unwrap();
    status.took = Some(status.started.elapsed());
    status.outcome = Some(Ok(quiz::verdict(22, 900)));
}
