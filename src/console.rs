use crate::Shared;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Child,
};

pub const STALLED_AFTER: std::time::Duration = std::time::Duration::from_secs(300);

const CAPACITY: usize = 16 * 1024;

#[derive(Default)]
pub struct Console {
    pub pid: Option<u32>,
    pub text: String,
}

impl Console {
    fn append(&mut self, text: &str) {
        self.text.push_str(text);
        let mut cut = self.text.len().saturating_sub(CAPACITY);
        while !self.text.is_char_boundary(cut) {
            cut += 1;
        }
        if cut > 0 {
            self.text.drain(..cut);
        }
    }
}

pub fn write(app: &Shared, id: i64, text: &str) {
    let mut controls = app.controls.lock().unwrap();
    if let Some(control) = controls.get_mut(&id) {
        let mut text = text.to_owned();
        for token in app.sessions.lock().unwrap().keys() {
            text = text.replace(token, "[redacted]");
        }
        if let Some(cap) = &control.capability {
            text = text.replace(cap, "[redacted]");
        }
        control.console.append(&text);
    }
}

// Only Codex output and item lifecycle events call this. HTTP polling and
// transport heartbeats deliberately do not extend the quiet-period timer.
pub fn progress(app: &Shared, id: i64) {
    if let Some(control) = app.controls.lock().unwrap().get_mut(&id) {
        control.last_progress = std::time::Instant::now();
    }
}

pub fn idle_for(app: &Shared, id: i64) -> Option<std::time::Duration> {
    app.controls
        .lock()
        .unwrap()
        .get(&id)
        .map(|control| control.last_progress.elapsed())
}

pub struct Reader(tokio::task::JoinHandle<()>);
impl Drop for Reader {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub fn attach(app: &Shared, id: i64, child: &mut Child) -> Reader {
    if let Some(control) = app.controls.lock().unwrap().get_mut(&id) {
        control.console.pid = child.id();
    }
    let stderr = child.stderr.take().expect("piped Codex stderr");
    let app = app.clone();
    Reader(tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            write(&app, id, &format!("[stderr] {line}\n"));
        }
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn bounded_unicode_tail() {
        let mut console = super::Console::default();
        console.append(&"둠".repeat(9000));
        console.append(" done");
        assert!(console.text.len() <= super::CAPACITY);
        assert!(console.text.ends_with("둠 done"));
    }
}
