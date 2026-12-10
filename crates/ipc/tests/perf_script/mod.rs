//! A scripted reader and the pull helpers the perf line-reader tests share.
#![expect(dead_code, reason = "each test file uses part of the helpers")]

use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use svapna_ipc::framing::{FrameError, LineReader};
use tokio::io::{AsyncRead, ReadBuf};

pub enum Item {
    Data(Vec<u8>, usize),
    Stall,
    Hang,
}

pub struct Script {
    items: VecDeque<Item>,
}

impl Script {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items: items.into(),
        }
    }

    pub fn chunks(data: &[u8], size: usize) -> Vec<Item> {
        data.chunks(size.max(1))
            .map(|c| Item::Data(c.to_vec(), 0))
            .collect()
    }
}

impl AsyncRead for Script {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.items.front_mut() {
            None => Poll::Ready(Ok(())),
            Some(Item::Stall) => {
                self.items.pop_front();
                Poll::Pending
            }
            Some(Item::Hang) => Poll::Pending,
            Some(Item::Data(v, at)) => {
                let n = (v.len() - *at).min(buf.remaining());
                buf.put_slice(&v[*at..*at + n]);
                *at += n;
                if *at == v.len() {
                    self.items.pop_front();
                }
                Poll::Ready(Ok(()))
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum R {
    Line(String),
    TooLong,
    Utf8,
    Io,
    Eof,
}

fn lift(r: Result<Option<String>, FrameError>) -> R {
    match r {
        Ok(Some(l)) => R::Line(l),
        Ok(None) => R::Eof,
        Err(FrameError::TooLong) => R::TooLong,
        Err(FrameError::InvalidUtf8) => R::Utf8,
        Err(FrameError::Io(_)) => R::Io,
    }
}

/// One `next_line` call, cancelled if it would wait (None).
pub async fn pull<T: AsyncRead + Unpin>(reader: &mut LineReader<T>) -> Option<R> {
    tokio::select! {
        biased;
        r = reader.next_line() => Some(lift(r)),
        () = std::future::ready(()) => None,
    }
}

/// Calls until end of input, a too-long line, or `max` calls; cancelled calls are retried.
pub async fn drain<T: AsyncRead + Unpin>(reader: &mut LineReader<T>, max: usize) -> Vec<R> {
    let mut out = Vec::new();
    for _ in 0..max {
        match pull(reader).await {
            None => {}
            Some(R::Eof) => {
                out.push(R::Eof);
                break;
            }
            Some(R::TooLong) => {
                out.push(R::TooLong);
                break;
            }
            Some(r) => out.push(r),
        }
    }
    out
}
