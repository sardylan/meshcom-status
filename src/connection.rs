use std::sync::Arc;

use tokio::sync::watch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Http,
    Console,
    Kiss,
}

impl Source {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Source::Http => "http",
            Source::Console => "console",
            Source::Kiss => "kiss",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) source: Source,
    pub(crate) connected: bool,
}

pub(crate) fn update(states: &mut [State], source: Source, connected: bool) -> bool {
    states
        .iter_mut()
        .find(|s| s.source == source && s.connected != connected)
        .map(|s| s.connected = connected)
        .is_some()
}

#[derive(Debug, Clone)]
pub(crate) struct Connections(Arc<watch::Sender<Vec<State>>>);

impl Connections {
    pub(crate) fn new() -> Connections {
        Connections(Arc::new(watch::Sender::new(vec![])))
    }

    pub(crate) fn add(&self, source: Source) -> Connection {
        self.0.send_modify(|states| {
            states.push(State {
                source,
                connected: false,
            })
        });
        Connection {
            source,
            all: self.clone(),
        }
    }

    pub(crate) fn current(&self) -> Vec<State> {
        self.0.borrow().clone()
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<Vec<State>> {
        self.0.subscribe()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Connection {
    source: Source,
    all: Connections,
}

impl Connection {
    pub(crate) fn set(&self, connected: bool) {
        self.all
            .0
            .send_if_modified(|states| update(states, self.source, connected));
    }

    pub(crate) fn open(&self) -> Open {
        self.set(true);
        Open(self.clone())
    }
}

pub(crate) struct Open(Connection);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(source: Source, connected: bool) -> State {
        State { source, connected }
    }

    #[test]
    fn update_reports_a_change_only() {
        let mut states = [state(Source::Http, false), state(Source::Console, true)];
        assert!(update(&mut states, Source::Http, true));
        assert!(!update(&mut states, Source::Http, true));
        assert!(!update(&mut states, Source::Kiss, true));
        assert_eq!(states, [state(Source::Http, true), state(Source::Console, true)]);
    }

    #[test]
    fn a_connection_starts_down_and_is_down_again_when_closed() {
        let all = Connections::new();
        let console = all.add(Source::Console);
        all.add(Source::Http).set(true);
        assert_eq!(
            all.current(),
            [state(Source::Console, false), state(Source::Http, true)]
        );
        {
            let _open = console.open();
            assert!(all.current()[0].connected);
        }
        assert!(!all.current()[0].connected);
    }

    #[test]
    fn subscribers_see_changes() {
        let all = Connections::new();
        let kiss = all.add(Source::Kiss);
        let mut rx = all.subscribe();
        rx.mark_unchanged();
        kiss.set(false);
        assert!(!rx.has_changed().unwrap());
        kiss.set(true);
        assert!(rx.has_changed().unwrap());
        assert!(rx.borrow_and_update()[0].connected);
    }
}
