//! Bounded, cancellation-safe control-channel adapters for Ncast.
//!
//! The transport layer never interprets a remote frame as a local consent or
//! authentication event. Message-ID replay/ordering enforcement lives here so
//! every concrete channel gets identical guards.
#![forbid(unsafe_code)]

use ncast_core::{Direction, Error as CoreError, Frame, FrameBuf, IdTracker};
use std::collections::VecDeque;

#[derive(Debug, PartialEq, Eq)]
pub enum TransportError {
    Core(CoreError),
    Closed,
    Full,
    Timeout,
}

impl From<CoreError> for TransportError {
    fn from(value: CoreError) -> Self {
        TransportError::Core(value)
    }
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportError::Core(e) => write!(f, "core wire error: {e}"),
            TransportError::Closed => f.write_str("channel is closed"),
            TransportError::Full => f.write_str("queue is full; apply backpressure"),
            TransportError::Timeout => f.write_str("channel timed out"),
        }
    }
}

impl std::error::Error for TransportError {}

pub type Result<T> = std::result::Result<T, TransportError>;

/// A minimal synchronous control channel. Implementations may be an in-memory
/// loopback, a WebRTC DataChannel adapter or a test double.
pub trait ControlChannel {
    /// Send one already-validated frame. Implementations must not reorder
    /// frames for an ordered channel.
    fn try_send(&mut self, frame: &Frame<'_>) -> Result<()>;
    /// Receive zero or one owned frame without blocking.
    fn try_recv(&mut self) -> Result<Option<FrameBuf>>;
    /// Close the channel; subsequent sends and receives fail with [`TransportError::Closed`].
    fn close(&mut self);
}

/// FIFO queue with an explicit byte and frame bound. Full queues reject new
/// input so a slow consumer never causes unbounded memory growth.
#[derive(Debug)]
pub struct BoundedQueue {
    frames: VecDeque<FrameBuf>,
    max_frames: usize,
    max_bytes: usize,
    bytes: usize,
    closed: bool,
}

impl BoundedQueue {
    pub fn new(max_frames: usize, max_bytes: usize) -> Self {
        Self {
            frames: VecDeque::new(),
            max_frames,
            max_bytes,
            bytes: 0,
            closed: false,
        }
    }

    pub fn push(&mut self, frame: FrameBuf) -> Result<()> {
        if self.closed {
            return Err(TransportError::Closed);
        }
        if self.frames.len() >= self.max_frames
            || self.bytes + frame.as_bytes().len() > self.max_bytes
        {
            return Err(TransportError::Full);
        }
        self.bytes += frame.as_bytes().len();
        self.frames.push_back(frame);
        Ok(())
    }

    pub fn pop(&mut self) -> Result<Option<FrameBuf>> {
        if let Some(frame) = self.frames.pop_front() {
            self.bytes -= frame.as_bytes().len();
            Ok(Some(frame))
        } else if self.closed {
            Err(TransportError::Closed)
        } else {
            Ok(None)
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

impl ControlChannel for BoundedQueue {
    fn try_send(&mut self, frame: &Frame<'_>) -> Result<()> {
        self.push(FrameBuf::from_frame(frame)?)
    }

    fn try_recv(&mut self) -> Result<Option<FrameBuf>> {
        self.pop()
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Wraps a channel and enforces strict monotonic message IDs per direction,
/// plus replay rejection. Both peers use one instance per connection generation.
pub struct IdTrackedChannel<C> {
    inner: C,
    tracker: IdTracker,
    direction: Direction,
}

impl<C: ControlChannel> IdTrackedChannel<C> {
    pub fn new(inner: C, direction: Direction) -> Self {
        Self {
            inner,
            tracker: IdTracker::new(),
            direction,
        }
    }

    pub fn send(&mut self, frame: &Frame<'_>) -> Result<()> {
        self.tracker.check(self.direction, frame.id)?;
        self.inner.try_send(frame)
    }

    pub fn recv(&mut self) -> Result<Option<FrameBuf>> {
        match self.inner.try_recv()? {
            Some(frame) => {
                self.tracker.check(self.direction, frame.id())?;
                Ok(Some(frame))
            }
            None => Ok(None),
        }
    }

    pub fn reset_generation(&mut self) {
        self.tracker.reset();
    }

    pub fn into_inner(self) -> C {
        self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ncast_core::Message;

    fn ping_frame(id: u64) -> FrameBuf {
        FrameBuf::from_bytes(Message::Ping { nonce: id }.to_frame(id).unwrap()).unwrap()
    }

    #[test]
    fn bounded_queue_enforces_limits() {
        let mut q = BoundedQueue::new(1, 512);
        q.push(ping_frame(1)).unwrap();
        assert_eq!(q.push(ping_frame(2)), Err(TransportError::Full));
        assert!(q.pop().unwrap().is_some());
        assert!(q.pop().unwrap().is_none());
        q.close();
        assert_eq!(q.pop(), Err(TransportError::Closed));
    }

    #[test]
    fn id_tracked_channel_rejects_replay() {
        let mut c = IdTrackedChannel::new(BoundedQueue::new(4, 4096), Direction::SenderToReceiver);
        let f = ping_frame(1);
        c.send(&f.decode().unwrap()).unwrap();
        assert_eq!(
            c.send(&f.decode().unwrap()),
            Err(TransportError::Core(CoreError::Id))
        );
    }

    #[test]
    fn id_tracked_channel_requires_monotonic() {
        let mut c = IdTrackedChannel::new(BoundedQueue::new(4, 4096), Direction::SenderToReceiver);
        c.send(&ping_frame(2).decode().unwrap()).unwrap();
        assert!(matches!(
            c.send(&ping_frame(1).decode().unwrap()),
            Err(TransportError::Core(CoreError::Id))
        ));
    }
}
