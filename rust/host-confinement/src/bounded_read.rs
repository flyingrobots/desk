//! Bounded streaming reader enforcing `max_bytes + 1` overflow detection without unbounded allocation.
#![deny(clippy::arithmetic_side_effects)]

use std::io::{self, Read};

use crate::{ByteLimit, ConfinementError, VirtualPath};

const CHUNK_BYTES: usize = 8192;

pub(crate) fn read_bounded<R: Read>(
    mut reader: R,
    path: &VirtualPath,
    max_bytes: ByteLimit,
) -> Result<Vec<u8>, ConfinementError> {
    let limit = max_bytes.as_usize();
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; CHUNK_BYTES];

    loop {
        let remaining = limit.saturating_sub(bytes.len());
        if remaining == 0 {
            if probe_exceeds_limit(&mut reader, path)? {
                let limit_u64 = u64::try_from(limit).unwrap_or(u64::MAX);
                return Err(ConfinementError::SizeLimitExceeded {
                    path: path.as_str().to_owned(),
                    limit: max_bytes,
                    observed: limit_u64.saturating_add(1),
                });
            }
            return Ok(bytes);
        }

        let to_read = remaining.min(CHUNK_BYTES);
        let Some(buf) = chunk.get_mut(..to_read) else {
            return Err(ConfinementError::Io {
                path: path.as_str().to_owned(),
                source: io::Error::other("bounded read chunk slice out of range"),
            });
        };
        match read_retry_eintr(&mut reader, buf, path)? {
            0 => return Ok(bytes),
            read_len => {
                let Some(valid) = buf.get(..read_len) else {
                    return Err(ConfinementError::Io {
                        path: path.as_str().to_owned(),
                        source: io::Error::other("reader returned length beyond buffer"),
                    });
                };
                bytes.extend_from_slice(valid);
            }
        }
    }
}

fn probe_exceeds_limit<R: Read>(
    reader: &mut R,
    path: &VirtualPath,
) -> Result<bool, ConfinementError> {
    let mut probe = [0_u8; 1];
    Ok(read_retry_eintr(reader, &mut probe, path)? > 0)
}

fn read_retry_eintr<R: Read>(
    reader: &mut R,
    buf: &mut [u8],
    path: &VirtualPath,
) -> Result<usize, ConfinementError> {
    loop {
        match reader.read(buf) {
            Ok(n) => return Ok(n),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                return Err(ConfinementError::WouldBlock {
                    path: path.as_str().to_owned(),
                });
            }
            Err(source) => {
                return Err(ConfinementError::Io {
                    path: path.as_str().to_owned(),
                    source,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Read};

    use super::read_bounded;
    use crate::{ByteLimit, ConfinementError, VirtualPath, VirtualPathError};

    struct CountingStream {
        remaining: usize,
        bytes_emitted: usize,
    }

    impl Read for CountingStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let take = self.remaining.min(buf.len());
            for slot in buf.iter_mut().take(take) {
                *slot = b'a';
            }
            self.remaining = self.remaining.saturating_sub(take);
            self.bytes_emitted = self.bytes_emitted.saturating_add(take);
            Ok(take)
        }
    }

    struct InterruptedThenData {
        interrupted: bool,
        payload: Cursor<Vec<u8>>,
    }

    impl Read for InterruptedThenData {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            self.payload.read(buf)
        }
    }

    struct WouldBlockReader;

    impl Read for WouldBlockReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::WouldBlock))
        }
    }

    #[test]
    fn streaming_read_bounded_stops_at_max_bytes_plus_one_without_draining_stream()
    -> Result<(), VirtualPathError> {
        let path = VirtualPath::parse("growing.bin")?;
        let mut stream = CountingStream {
            remaining: 10 * 1024 * 1024,
            bytes_emitted: 0,
        };
        let result = read_bounded(&mut stream, &path, ByteLimit::new(32));
        assert!(matches!(
            result,
            Err(ConfinementError::SizeLimitExceeded {
                limit,
                observed: 33,
                ..
            }) if limit == ByteLimit::new(32)
        ));
        assert_eq!(stream.bytes_emitted, 33);
        Ok(())
    }

    #[test]
    fn streaming_read_bounded_accepts_exact_limit_and_zero_limit() -> Result<(), VirtualPathError> {
        let path = VirtualPath::parse("exact.bin")?;
        let exact = read_bounded(Cursor::new(vec![b'k'; 16]), &path, ByteLimit::new(16));
        assert!(matches!(exact, Ok(ref bytes) if bytes.len() == 16));

        let empty = read_bounded(Cursor::new(Vec::<u8>::new()), &path, ByteLimit::new(0));
        assert!(matches!(empty, Ok(ref bytes) if bytes.is_empty()));

        let over_zero = read_bounded(Cursor::new(vec![b'x']), &path, ByteLimit::new(0));
        assert!(matches!(
            over_zero,
            Err(ConfinementError::SizeLimitExceeded { observed: 1, .. })
        ));
        Ok(())
    }

    #[test]
    fn streaming_read_bounded_retries_eintr_and_maps_would_block() -> Result<(), VirtualPathError> {
        let path = VirtualPath::parse("signal.bin")?;
        let retried = read_bounded(
            InterruptedThenData {
                interrupted: false,
                payload: Cursor::new(b"ok".to_vec()),
            },
            &path,
            ByteLimit::new(16),
        );
        assert!(matches!(retried, Ok(ref bytes) if bytes == b"ok"));

        let blocked = read_bounded(WouldBlockReader, &path, ByteLimit::new(16));
        assert!(matches!(blocked, Err(ConfinementError::WouldBlock { .. })));
        Ok(())
    }
}
