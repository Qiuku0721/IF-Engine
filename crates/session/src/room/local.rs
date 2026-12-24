//! In-process hotseat clock. No listener, invitation or network client.
//! Uses Room commands and journal replay, including for a single human seat.
use super::*;
use crate::map_view::StrategyOrder;

pub struct LocalClock {
    room: Room,
    current: usize,
}
impl LocalClock {
    pub fn new(content: Validated, seats: Vec<String>, save: Option<&str>) -> Result<Self> {
        let invites = seats
            .into_iter()
            .map(|name| (name, String::new()))
            .collect();
        let mut room = Room::build(
            content,
            invites,
            Settings {
                shared_clock: true,
                ..Default::default()
            },
            "local".into(),
            save,
            true,
        )?;
        Self::connect(&mut room);
        for i in 0..room.members.len() {
            room.command(i as u64, room.version(), Command::Ready(true), 0)?;
        }
        room.command(0, room.version(), Command::Start, 0)?;
        Ok(Self { room, current: 0 })
    }
    fn connect(room: &mut Room) {
        for (i, link) in room.links.iter_mut().enumerate() {
            link.connection = Some(i as u64);
            link.ready = true;
        }
    }
    pub fn switch(&mut self, country: &str) -> Result<()> {
        self.current = self
            .room
            .members
            .iter()
            .position(|m| m.name == country)
            .ok_or("unknown local seat")?;
        Ok(())
    }
    /// Execution policy is process-local. It never changes the checkpoint format.
    pub fn set_execution(&mut self, execution: game_sim::Execution) {
        self.room.execution = execution;
    }
    pub fn state_digest(&self) -> Result<String> {
        self.room.engine.state_digest()
    }
    pub fn view(&self) -> Result<View> {
        self.room.engine.view(self.room.members[self.current].seat)
    }
    pub(crate) fn engine(&self) -> &Engine {
        &self.room.engine
    }
    pub fn pending(&self) -> usize {
        self.room.orders.len() - self.room.pending
    }
    pub fn tickets(&self) -> impl DoubleEndedIterator<Item = &Ticket> {
        self.room
            .orders
            .iter()
            .filter(|o| o.actor == self.current)
            .map(|o| &o.ticket)
    }
    pub(crate) fn blocked(&self) -> Result<()> {
        self.room.blocked(0)
    }
    pub(crate) fn due(&self, now: u64) -> bool {
        self.room.due(now)
    }
    pub(crate) fn speed(&self) -> u8 {
        self.room.speed
    }
    pub fn next_request(&self) -> Result<u64> {
        self.room.next(self.current)
    }
    pub fn ticket(&self, request: u64) -> Option<&Ticket> {
        self.room
            .orders
            .iter()
            .rev()
            .find(|o| o.actor == self.current && o.ticket.request == request)
            .map(|o| &o.ticket)
    }
    /// Keep this command for retries. Preparing again allocates the next request.
    pub fn prepare(&self, action: StrategyOrder) -> Result<Command> {
        let v = self.view()?;
        game_protocol::CommandContext::from_view(&v, self.next_request()?).prepare(action)
    }
    pub fn command(&mut self, cmd: Command, now_ms: u64) -> Result<Option<Ticket>> {
        self.room
            .command(self.current as u64, self.room.version(), cmd, now_ms)
    }
    pub fn pulse(&mut self, now_ms: u64) -> Result<()> {
        self.room.pulse(now_ms)
    }
    pub fn checkpoint(&self) -> Result<Vec<u8>> {
        self.room.checkpoint()
    }
    pub fn restore(content: Validated, country: &str, bytes: &[u8]) -> Result<Self> {
        let mut room = Room::restore_mode(content, "local".into(), bytes, true)?;
        if !room.started
            || room.settings
                != (Settings {
                    shared_clock: true,
                    ..Default::default()
                })
        {
            return Err("invalid local clock settings".into());
        }
        Self::connect(&mut room);
        let mut clock = Self { room, current: 0 };
        clock.switch(country)?;
        Ok(clock)
    }
    /// Export only a settled world. Checkpoints also preserve pending requests.
    pub fn export_world(&self) -> Result<String> {
        if self.room.pending != self.room.orders.len() {
            return Err("pending orders require a checkpoint".into());
        }
        self.room.world()
    }
}
