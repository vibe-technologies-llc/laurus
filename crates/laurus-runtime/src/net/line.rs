use std::{
    mem,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use laurus_net::{Channel, Conditions, Endpoint, Event, Key, Meeting, PeerId, Result, Traffic};
use parking_lot::Mutex;

pub const MOST_BYTES_AWAITED: usize = 64 << 20;
const MOST_AWAITED: usize = 1 << 16;

struct Ends {
    endpoint: Endpoint,
    born: Instant,
    passed: Duration,
    awaited: Vec<Event>,
    bytes_awaited: usize,
}

#[derive(Clone)]
pub struct Line(Arc<Mutex<Ends>>);

const fn bytes_of(event: &Event) -> usize {
    match event {
        Event::Heard { bytes, .. } => bytes.len(),
        Event::Met { .. } | Event::Left { .. } => 0,
    }
}

const fn is_lost_by_waiting(event: &Event) -> bool {
    matches!(
        event,
        Event::Heard {
            channel: Channel::Unreliable | Channel::Sequenced,
            ..
        }
    )
}

impl Ends {
    fn now(&self) -> Instant {
        self.born + self.passed
    }

    fn turns(&mut self) -> Vec<Event> {
        self.endpoint.turn(self.now()).unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the network failed a turn"
            );
            Vec::new()
        })
    }

    fn awaits(&mut self, event: Event) {
        self.bytes_awaited += bytes_of(&event);
        self.awaited.push(event);
    }

    const fn has_room(&self) -> bool {
        self.bytes_awaited < MOST_BYTES_AWAITED && self.awaited.len() < MOST_AWAITED
    }
}

impl Drop for Ends {
    fn drop(&mut self) {
        let met: Vec<PeerId> = self.endpoint.met().map(|(peer, _)| peer).collect();
        let now = self.now();

        for peer in met {
            self.endpoint.leave(peer, now);
        }
    }
}

impl Line {
    pub fn over(endpoint: Endpoint, born: Instant) -> Self {
        Self(Arc::new(Mutex::new(Ends {
            endpoint,
            born,
            passed: Duration::ZERO,
            awaited: Vec::new(),
            bytes_awaited: 0,
        })))
    }

    pub fn passed(&self) -> Duration {
        self.0.lock().passed
    }

    pub fn passes(&self, passed: Duration) {
        self.0.lock().passed += passed;
    }

    pub fn awaits(&self, event: Event) {
        self.0.lock().awaits(event);
    }

    pub fn turns(&self) -> Vec<Event> {
        self.0.lock().turns()
    }

    pub fn takes_what_was_awaited(&self) -> Vec<Event> {
        let mut ends = self.0.lock();

        ends.bytes_awaited = 0;

        mem::take(&mut ends.awaited)
    }

    pub fn has_room(&self) -> bool {
        self.0.lock().has_room()
    }

    pub fn takes_the_last_that<T>(&self, mut is: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
        let mut ends = self.0.lock();
        let mut last = None;
        let mut taken = 0;

        ends.awaited.retain(|event| {
            let Event::Heard {
                channel: Channel::Reliable,
                bytes,
                ..
            } = event
            else {
                return true;
            };
            let Some(found) = is(bytes) else {
                return true;
            };

            last = Some(found);
            taken += bytes.len();

            false
        });
        ends.bytes_awaited -= taken;

        last
    }

    pub fn is_kept_up(&self, passed: Duration) {
        let mut ends = self.0.lock();

        if !ends.has_room() {
            return;
        }

        ends.passed += passed;

        for event in ends.turns() {
            if !is_lost_by_waiting(&event) {
                ends.awaits(event);
            }
        }
    }

    pub fn awaits_what_must_arrive(&self, event: Event) {
        if !is_lost_by_waiting(&event) {
            self.awaits(event);
        }
    }

    pub fn send(&self, peer: PeerId, channel: Channel, bytes: &[u8]) -> Result<()> {
        self.0.lock().endpoint.send(peer, channel, bytes)
    }

    pub fn leave(&self, peer: PeerId) {
        let mut ends = self.0.lock();

        let now = ends.now();

        ends.endpoint.leave(peer, now);
    }

    pub fn meets(&self, meeting: &Meeting) -> Result<Option<PeerId>> {
        let mut ends = self.0.lock();

        let now = ends.now();

        ends.endpoint.meets(meeting, now)
    }

    pub fn worsens(&self, conditions: Conditions, seed: u64) {
        self.0.lock().endpoint.worsens(conditions, seed);
    }

    pub fn goes_dead(&self, lasts: Duration) {
        self.0.lock().endpoint.goes_dead(lasts);
    }

    pub fn traffic(&self) -> Traffic {
        self.0.lock().endpoint.traffic()
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.0.lock().endpoint.address()
    }

    pub fn key(&self) -> Key {
        self.0.lock().endpoint.key().clone()
    }

    pub fn bytes_ahead(&self, peer: PeerId) -> usize {
        self.0.lock().endpoint.bytes_ahead(peer)
    }

    pub fn there_and_back(&self, peer: PeerId) -> Option<Duration> {
        self.0.lock().endpoint.there_and_back(peer)
    }

    pub fn lost_on_the_way_here(&self, peer: PeerId) -> Option<f32> {
        self.0.lock().endpoint.lost_on_the_way_here(peer)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };

    use laurus_net::{Channel, Endpoint, Event, Key, Path, PeerId};

    use super::{Line, MOST_AWAITED};

    const A_TURN: Duration = Duration::from_millis(20);
    const MOST_TURNS: usize = 500;

    fn line() -> Line {
        let key = Key::new().expect("a key");
        let endpoint = Endpoint::bind(([127, 0, 0, 1], 0).into(), key).expect("an endpoint");

        Line::over(endpoint, Instant::now())
    }

    fn met_by(there: &Line, here: &Line) -> (PeerId, Event) {
        let path = Path::Direct(here.address().expect("an address"));
        let now = there.0.lock().now();

        let peer = there
            .0
            .lock()
            .endpoint
            .calls(path, None, now)
            .expect("a call");

        for _ in 0..MOST_TURNS {
            here.passes(A_TURN);
            there.passes(A_TURN);
            there.turns();

            if let Some(met) = here.turns().pop() {
                there.turns();

                return (peer, met);
            }

            sleep(Duration::from_millis(1));
        }

        panic!("nobody is met");
    }

    #[test]
    fn a_line_kept_up_holds_what_is_sent_surely_in_its_order_and_lets_go_of_what_grows_stale() {
        let [here, there] = [line(), line()];

        let (peer, _) = met_by(&there, &here);

        for number in 0..3_u8 {
            there
                .send(peer, Channel::Reliable, &[number])
                .expect("it is sent");
            there
                .send(peer, Channel::Unreliable, &[100 + number])
                .expect("it is sent");
        }

        for _ in 0..MOST_TURNS / 5 {
            there.passes(A_TURN);
            there.turns();
            here.is_kept_up(A_TURN);
            sleep(Duration::from_millis(1));
        }

        let held: Vec<Vec<u8>> = here
            .takes_what_was_awaited()
            .into_iter()
            .filter_map(|event| match event {
                Event::Heard { bytes, .. } => Some(bytes),
                Event::Met { .. } | Event::Left { .. } => None,
            })
            .collect();

        assert_eq!(held, [[0], [1], [2]]);
    }

    #[test]
    fn a_line_that_holds_as_much_as_it_may_hears_no_more_until_it_is_taken() {
        let [here, there] = [line(), line()];

        let (_, met) = met_by(&there, &here);

        for _ in 0..MOST_AWAITED {
            here.awaits(met.clone());
        }

        let passed = here.passed();

        here.is_kept_up(A_TURN);

        assert!(!here.has_room());
        assert_eq!(here.passed(), passed);

        assert_eq!(here.takes_what_was_awaited().len(), MOST_AWAITED);

        here.is_kept_up(A_TURN);

        assert!(here.has_room());
        assert_eq!(here.passed(), passed + A_TURN);
    }
}
