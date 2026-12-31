//! Asks a model every question in `questions.rs` and marks the answers.
//!
//! It asks through llama-server, so the model has the same settings as when you chat.

use std::{
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    thread,
    time::Duration,
};

use crate::{
    questions::{self, QUESTIONS},
    results,
    runner::Worker,
};

/// Give up on a question after this many tokens, in case it's going round in circles.
const MAX_TOKENS: u64 = 16_000;

const INSTRUCTIONS: &str = "Work out the answer, then finish with one last line that says \
    \"ANSWER: \" followed by just the answer, with no explanation.";

#[derive(Clone, Default, PartialEq)]
pub enum Answer {
    #[default]
    Waiting,
    Thinking,
    Marked {
        right: bool,
        given: String,
        tokens: u64,
    },
}

impl Worker {
    /// Load the model, ask everything, then put back whichever model was there before.
    pub fn quiz(&self) -> Result<String, String> {
        let model = &self.plan.model.name;
        let before = self.server.in_use()?;
        if let Some(before) = &before
            && self.server.is_busy(before)
        {
            return Err(format!("{before} is busy with a chat. Try again when it's done."));
        }
        self.status.lock().unwrap().answers = vec![Answer::Waiting; QUESTIONS.len()];
        let outcome = self.load_and_ask();
        if let Some(before) = before
            && before != *model
        {
            self.server.load(&before)?;
        }
        outcome
    }

    fn load_and_ask(&self) -> Result<String, String> {
        let model = &self.plan.model.name;
        if self.server.status(model)? != "loaded" {
            self.doing("Loading the model");
            self.server.load(model)?;
            thread::sleep(Duration::from_secs(2));
            loop {
                match self.server.status(model)?.as_str() {
                    "loaded" => break,
                    "loading" => self.check_heat_and_cancel()?,
                    _ => return Err(format!("{model} didn't load.")),
                }
                thread::sleep(Duration::from_secs(1));
            }
        }

        self.doing("Asking questions");
        // Ask as many at once as the model has slots
        let at_once = self.plan.model.settings.get("parallel");
        let at_once = at_once.and_then(|n| n.parse().ok()).unwrap_or(1).max(1);
        let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
        thread::scope(|scope| {
            let askers: Vec<_> =
                (0..at_once).map(|_| scope.spawn(|| self.ask_until_done(&next, &stop))).collect();
            let mut checked = Ok(());
            while checked.is_ok() && !askers.iter().all(|asker| asker.is_finished()) {
                checked = self.check_heat_and_cancel();
                thread::sleep(Duration::from_millis(500));
            }
            stop.store(checked.is_err(), Relaxed);
            let asked: Vec<_> = askers.into_iter().map(|asker| asker.join().unwrap()).collect();
            checked?;
            asked.into_iter().collect::<Result<(), String>>()
        })?;

        let answers = self.status.lock().unwrap().answers.clone();
        let (right, tokens) = score(&answers);
        let each = tokens / QUESTIONS.len() as u64;
        results::save_quiz(model, right, QUESTIONS.len(), each)
            .map_err(|error| format!("Couldn't save the result: {error}"))?;
        Ok(verdict(right, each))
    }

    fn ask_until_done(&self, next: &AtomicUsize, stop: &AtomicBool) -> Result<(), String> {
        loop {
            let index = next.fetch_add(1, Relaxed);
            let Some(question) = QUESTIONS.get(index) else { return Ok(()) };
            let mark = |answer| self.status.lock().unwrap().answers[index] = answer;
            mark(Answer::Thinking);

            let prompt = format!("{}\n\n{INSTRUCTIONS}", question.text);
            let reply = self.server.ask(&self.plan.model.name, &prompt, MAX_TOKENS, stop);
            if stop.load(Relaxed) {
                return Ok(());
            }
            let reply = reply.inspect_err(|_| next.store(QUESTIONS.len(), Relaxed))?;
            let given = final_answer(&reply.text);
            let right = questions::is_right(question, &given);
            mark(Answer::Marked { right, given, tokens: reply.tokens });
        }
    }
}

/// How many are right, and how many tokens they used between them.
fn score(answers: &[Answer]) -> (usize, u64) {
    answers.iter().fold((0, 0), |(total_right, total_tokens), answer| match answer {
        Answer::Marked { right, tokens, .. } => {
            (total_right + *right as usize, total_tokens + tokens)
        }
        _ => (total_right, total_tokens),
    })
}

pub fn verdict(right: usize, tokens_each: u64) -> String {
    format!(
        "{right} out of {} right, using about {tokens_each} tokens for each answer. \
         A difference of 1 or 2 between models could just be luck.",
        QUESTIONS.len()
    )
}

/// Whatever comes after the last "ANSWER:", or nothing if it never gave one.
fn final_answer(text: &str) -> String {
    let answer = text.rsplit_once("ANSWER:").map_or("", |(_, answer)| answer);
    let line = answer.lines().map(|line| line.trim_matches([' ', '*'])).find(|l| !l.is_empty());
    line.unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_final_answer() {
        assert_eq!(final_answer("It's 4.\n\n**ANSWER: 42**"), "42");
        assert_eq!(final_answer("ANSWER: 1\nWait, no.\nANSWER:\n`2`"), "`2`");
        assert_eq!(final_answer("I ran out of"), "");
    }
}
