//! One song streamed into memory with HTTP range requests, plus the rodio Source decoding it.
//!
//! The buffer is a contiguous prefix of the file, filled front to back in ranged 1 MiB chunks
//! (bytes below HEAD_LIMIT from the fast head URL, the rest from the full URL). Nothing is written
//! to disk. The decoder reads it as a non-seekable stream, because itag 140 is a fragmented (DASH)
//! mp4: in seekable mode symphonia walks every fragment header across the whole file before it can
//! start. Seeks rebuild the decoder from the in-memory prefix and seek forward from there.

use crate::resolver::{Resolver, Src, HEAD_LIMIT};
use anyhow::{anyhow, Result};
use parking_lot::{Condvar, Mutex};
use rodio::{source::SeekError, Decoder, Source};
use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

const CHUNK: u64 = 1 << 20;
/// A prewarmed (not yet playing) stream fetches only this much.
const PREWARM: u64 = 1 << 20;
/// A read gives up after waiting this long for its bytes.
const READ_WAIT: Duration = Duration::from_secs(25);

struct Buf {
    data: Vec<u8>,
    head: Option<Src>,
    full: Option<Src>,
    full_err: Option<String>,
    err: Option<String>,
}

pub struct Stream {
    pub id: String,
    total: u64,
    dur: f64,
    buf: Mutex<Buf>,
    cv: Condvar,
    wake: tokio::sync::Notify,
    cancel: AtomicBool,
    active: AtomicBool,
    /// The yt-dlp resolve; aborted (which kills the process) on cancel.
    full_job: Mutex<Option<tokio::task::AbortHandle>>,
}

impl Stream {
    /// Resolve `id` and start fetching. Returns as soon as one URL is known. With `active` false
    /// (prewarm) only the first chunk is fetched until `activate()`.
    pub async fn open(res: Arc<Resolver>, id: String, active: bool) -> Result<Arc<Stream>> {
        let r = res.clone();
        let fid = id.clone();
        let full_task = tokio::spawn(async move { r.full(&fid).await.map_err(|e| e.to_string()) });
        let (head, full_task, first) = match res.head(&id).await {
            Ok(h) => (Some(h.clone()), Some(full_task), h),
            Err(head_err) => {
                let f = full_task.await.map_err(|e| anyhow!("{e}"))?.map_err(|e| anyhow!("{e} ({head_err})"))?;
                (None, None, f)
            }
        };
        let full = if head.is_none() { Some(first.clone()) } else { None };
        let s = Arc::new(Stream {
            id,
            total: first.clen,
            dur: first.dur,
            buf: Mutex::new(Buf { data: Vec::with_capacity(first.clen.min(CHUNK) as usize), head, full, full_err: None, err: None }),
            cv: Condvar::new(),
            wake: tokio::sync::Notify::new(),
            cancel: AtomicBool::new(false),
            active: AtomicBool::new(active),
            full_job: Mutex::new(None),
        });
        if let Some(t) = full_task {
            *s.full_job.lock() = Some(t.abort_handle());
            let weak = Arc::downgrade(&s);
            tokio::spawn(async move {
                let r = t.await.map_err(|e| e.to_string()).and_then(|r| r);
                let Some(s2) = weak.upgrade() else { return };
                s2.full_job.lock().take();
                {
                    let mut b = s2.buf.lock();
                    match r {
                        Ok(f) if b.head.as_ref().is_none_or(|h| h.same_file(&f)) => b.full = Some(f),
                        Ok(_) => b.full_err = Some("stream changed on the server".into()),
                        Err(e) => b.full_err = Some(e),
                    }
                }
                s2.wake.notify_one();
            });
        }
        tokio::spawn(s.clone().fetch_loop(res.http().clone()));
        Ok(s)
    }

    pub fn activate(&self) {
        self.active.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// Stop fetching and fail any blocked read right away.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(j) = self.full_job.lock().take() {
            j.abort();
        }
        self.wake.notify_one();
        self.cv.notify_all();
    }

    pub fn error(&self) -> Option<String> {
        self.buf.lock().err.clone()
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn fail(&self, e: String) {
        self.buf.lock().err = Some(e);
        self.cv.notify_all();
    }

    async fn fetch_loop(self: Arc<Self>, http: reqwest::Client) {
        let mut fails = 0;
        loop {
            if self.cancelled() {
                return;
            }
            // Pick the next range and which URL may serve it.
            let plan = {
                let b = self.buf.lock();
                let start = b.data.len() as u64;
                if start >= self.total {
                    return;
                }
                let limit = if self.active.load(Ordering::SeqCst) { self.total } else { PREWARM.min(self.total) };
                let end = (start + CHUNK).min(limit);
                if start >= limit {
                    None
                } else if let (true, Some(h)) = (end <= HEAD_LIMIT, &b.head) {
                    Some((h.url.clone(), end, true))
                } else if let Some(f) = &b.full {
                    Some((f.url.clone(), end, false))
                } else if let Some(e) = &b.full_err {
                    let e = e.clone();
                    drop(b);
                    self.fail(e);
                    return;
                } else {
                    None
                }
            };
            let Some((url, end, is_head)) = plan else {
                let _ = tokio::time::timeout(Duration::from_millis(500), self.wake.notified()).await;
                continue;
            };
            let start = self.buf.lock().data.len() as u64;
            match self.fetch(&http, &url, start, end).await {
                Ok(()) => fails = 0,
                Err(e) if is_head => {
                    // Expired or refused: the full URL serves these bytes too.
                    let _ = e;
                    self.buf.lock().head = None;
                }
                Err(e) => {
                    // A fresh yt-dlp URL 403s for its first ~2-3s, so keep retrying for ~10s.
                    fails += 1;
                    if fails >= 20 {
                        self.fail(format!("stream failed: {e}"));
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
        }
    }

    async fn fetch(&self, http: &reqwest::Client, url: &str, start: u64, end: u64) -> Result<()> {
        let req = http.get(url).header("Range", format!("bytes={}-{}", start, end - 1)).header("Accept-Encoding", "identity").send();
        let mut res = tokio::time::timeout(Duration::from_secs(15), req).await.map_err(|_| anyhow!("timed out"))??;
        if !res.status().is_success() {
            return Err(anyhow!("HTTP {}", res.status()));
        }
        loop {
            let chunk = tokio::time::timeout(Duration::from_secs(15), res.chunk()).await.map_err(|_| anyhow!("timed out"))??;
            let Some(c) = chunk else { break };
            if self.cancelled() {
                return Ok(());
            }
            let mut b = self.buf.lock();
            let room = (end - b.data.len() as u64) as usize;
            b.data.extend_from_slice(&c[..c.len().min(room)]);
            drop(b);
            self.cv.notify_all();
        }
        if (self.buf.lock().data.len() as u64) < end && !self.cancelled() {
            return Err(anyhow!("short read"));
        }
        Ok(())
    }
}

/// Read + Seek over the stream's buffer. Blocks only while its own bytes are still in flight.
pub struct Reader {
    s: Arc<Stream>,
    pos: u64,
}

impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.pos >= self.s.total {
            return Ok(0);
        }
        let deadline = Instant::now() + READ_WAIT;
        let mut b = self.s.buf.lock();
        loop {
            if self.s.cancelled() {
                return Err(io::Error::other("cancelled"));
            }
            let have = b.data.len() as u64;
            if self.pos < have {
                let n = ((have - self.pos) as usize).min(out.len());
                let p = self.pos as usize;
                out[..n].copy_from_slice(&b.data[p..p + n]);
                self.pos += n as u64;
                return Ok(n);
            }
            if let Some(e) = &b.err {
                return Err(io::Error::other(e.clone()));
            }
            if Instant::now() > deadline {
                b.err = Some("network stalled".into());
                return Err(io::Error::new(io::ErrorKind::TimedOut, "network stalled"));
            }
            self.s.cv.wait_for(&mut b, Duration::from_millis(200));
        }
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let p = match to {
            SeekFrom::Start(p) => p as i64,
            SeekFrom::End(d) => self.s.total as i64 + d,
            SeekFrom::Current(d) => self.pos as i64 + d,
        };
        if p < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.pos = p as u64;
        Ok(self.pos)
    }
}

fn decoder(s: &Arc<Stream>) -> Result<Decoder<Reader>, String> {
    Decoder::builder()
        .with_data(Reader { s: s.clone(), pos: 0 })
        .with_hint("m4a")
        .with_mime_type("audio/mp4")
        .with_seekable(false)
        .build()
        .map_err(|e| e.to_string())
}

/// rodio Source over a Stream. Seeking rebuilds the decoder (all in memory up to the play
/// position) and seeks forward, since the non-seekable demuxer can't go backward.
pub struct StreamSource {
    s: Arc<Stream>,
    dec: Decoder<Reader>,
}

impl StreamSource {
    /// Blocks until the first audio frame is decoded; call off the audio thread.
    pub fn new(s: Arc<Stream>) -> Result<Self, String> {
        Ok(Self { dec: decoder(&s)?, s })
    }
}

impl Iterator for StreamSource {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        self.dec.next()
    }
}

impl Source for StreamSource {
    fn current_span_len(&self) -> Option<usize> {
        self.dec.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.dec.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.dec.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        (self.s.dur > 0.0).then(|| Duration::from_secs_f64(self.s.dur)).or_else(|| self.dec.total_duration())
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let other = |e: String| SeekError::Other(Arc::new(io::Error::other(e)));
        let mut d = decoder(&self.s).map_err(other)?;
        if !pos.is_zero() {
            d.try_seek(pos)?;
        }
        self.dec = d;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(data: &[u8], total: u64) -> Reader {
        Reader {
            s: Arc::new(Stream {
                id: "test".into(),
                total,
                dur: 0.0,
                buf: Mutex::new(Buf {
                    data: data.to_vec(),
                    head: None,
                    full: None,
                    full_err: None,
                    err: None,
                }),
                cv: Condvar::new(),
                wake: tokio::sync::Notify::new(),
                cancel: AtomicBool::new(false),
                active: AtomicBool::new(false),
                full_job: Mutex::new(None),
            }),
            pos: 0,
        }
    }

    #[test]
    fn reads_buffered_bytes_in_order_and_advances_position() {
        let mut r = reader(b"abcdef", 6);
        let mut out = [0; 4];
        assert_eq!(r.read(&mut out).unwrap(), 4);
        assert_eq!(&out, b"abcd");
        assert_eq!(r.pos, 4);
        assert_eq!(r.read(&mut out).unwrap(), 2);
        assert_eq!(&out, b"efcd");
        assert_eq!(r.pos, 6);
        assert_eq!(r.read(&mut out).unwrap(), 0);
    }

    #[test]
    fn read_returns_available_prefix_without_waiting_for_total() {
        let mut r = reader(b"abc", 10);
        let mut out = [0; 10];
        assert_eq!(r.read(&mut out).unwrap(), 3);
        assert_eq!(&out[..3], b"abc");
        assert_eq!(r.pos, 3);
    }

    #[test]
    fn empty_read_does_not_wait_or_advance() {
        let mut r = reader(b"", 10);
        assert_eq!(r.read(&mut []).unwrap(), 0);
        assert_eq!(r.pos, 0);
    }

    #[test]
    fn seek_start_end_and_current_control_next_read() {
        let mut r = reader(b"abcdef", 6);
        for (seek, expected, byte) in [
            (SeekFrom::Start(2), 2, b'c'),
            (SeekFrom::Current(1), 4, b'e'),
            (SeekFrom::Current(-3), 2, b'c'),
            (SeekFrom::End(-1), 5, b'f'),
            (SeekFrom::Start(0), 0, b'a'),
        ] {
            assert_eq!(r.seek(seek).unwrap(), expected);
            let mut out = [0];
            assert_eq!(r.read(&mut out).unwrap(), 1);
            assert_eq!(out[0], byte);
        }
    }

    #[test]
    fn negative_seeks_are_rejected_without_changing_position() {
        let mut r = reader(b"abcdef", 6);
        r.seek(SeekFrom::Start(2)).unwrap();
        for seek in [SeekFrom::Current(-3), SeekFrom::End(-7)] {
            assert_eq!(r.seek(seek).unwrap_err().kind(), io::ErrorKind::InvalidInput);
            assert_eq!(r.pos, 2);
        }
        let mut out = [0];
        r.read_exact(&mut out).unwrap();
        assert_eq!(&out, b"c");
    }

    #[test]
    fn reads_at_or_past_total_return_zero() {
        let mut r = reader(b"abc", 3);
        for (seek, expected) in [
            (SeekFrom::End(0), 3),
            (SeekFrom::End(2), 5),
            (SeekFrom::Current(2), 7),
            (SeekFrom::Start(10), 10),
        ] {
            assert_eq!(r.seek(seek).unwrap(), expected);
            let mut out = [42];
            assert_eq!(r.read(&mut out).unwrap(), 0);
            assert_eq!(out, [42]);
            assert_eq!(r.pos, expected);
        }
        assert_eq!(reader(b"", 0).read(&mut [0]).unwrap(), 0);
    }
}
