//! One request and one bounded reply on a connection of its own. Redirects
//! are not followed. A reply is never printed: it can hold configuration.
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::{Instant, timeout_at},
};

/// The most a reply's status line and headers may take.
const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
/// The most one chunk's size line may take.
const MAX_CHUNK_LINE: usize = 1024;

pub struct Reply {
    /// A final status.
    pub status: u16,
    /// Absent if it is missing, cut, too large or badly framed. The status
    /// holds all the same.
    pub body: Option<Vec<u8>>,
    /// Absent if the reply names none, or not exactly one.
    pub revision: Option<Revision>,
}

/// The strong ETag of a reply, only to be compared with another one. Incus
/// makes it as a plain hash of the content, so values that can be guessed can
/// be found out from it. That is why it cannot be printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Revision(Vec<u8>);

impl Revision {
    /// A quoted text with something in it. A weak one may stand for contents
    /// that differ.
    pub fn new(value: &[u8]) -> Option<Self> {
        let text = value.strip_prefix(b"\"")?.strip_suffix(b"\"")?;
        let whole = !text.is_empty() && !text.contains(&b'"');
        whole.then(|| Self(text.into()))
    }
}

/// Send the request and read the reply. Without a complete head by the
/// deadline there is no reply, and the server may still have the request.
pub async fn exchange(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    request: &str,
    limit: usize,
    deadline: Instant,
) -> Option<Reply> {
    let head = async {
        stream.write_all(request.as_bytes()).await.ok()?;
        stream.flush().await.ok()?;
        let mut reader = Reader {
            stream,
            held: Vec::new(),
        };
        let head = reader.head().await?;
        Some((reader, head))
    };
    let (mut reader, head) = timeout_at(deadline, head).await.ok()??;
    let body = timeout_at(deadline, reader.body(head.framing, limit)).await;
    Some(Reply {
        status: head.status,
        body: body.ok().flatten(),
        revision: head.revision,
    })
}

struct Head {
    status: u16,
    framing: Framing,
    revision: Option<Revision>,
}

enum Framing {
    Length(usize),
    Chunked,
    /// Absent, repeated or contradictory.
    Unclear,
}

struct Reader<S> {
    stream: S,
    /// Read but not used yet.
    held: Vec<u8>,
}

impl<S: AsyncRead + Unpin> Reader<S> {
    async fn more(&mut self) -> Option<()> {
        let read = self.stream.read_buf(&mut self.held).await.ok()?;
        (read > 0).then_some(())
    }

    async fn head(&mut self) -> Option<Head> {
        loop {
            if let Some((used, head)) = head(&self.held)? {
                self.held.drain(..used);
                return Some(head);
            }
            if self.held.len() > MAX_HEAD {
                return None;
            }
            self.more().await?;
        }
    }

    async fn body(&mut self, framing: Framing, limit: usize) -> Option<Vec<u8>> {
        match framing {
            Framing::Length(length) if length <= limit => self.take(length).await,
            Framing::Chunked => self.chunks(limit).await,
            _ => None,
        }
    }

    async fn take(&mut self, length: usize) -> Option<Vec<u8>> {
        while self.held.len() < length {
            self.more().await?;
        }
        let rest = self.held.split_off(length);
        Some(std::mem::replace(&mut self.held, rest))
    }

    async fn chunks(&mut self, limit: usize) -> Option<Vec<u8>> {
        let mut body = Vec::new();
        loop {
            let size = self.chunk_size().await?;
            if size > limit - body.len() {
                return None;
            }
            // The last chunk is empty. What may follow it says nothing.
            if size == 0 {
                return Some(body);
            }
            body.append(&mut self.take(size).await?);
            if self.take(2).await? != b"\r\n" {
                return None;
            }
        }
    }

    async fn chunk_size(&mut self) -> Option<usize> {
        loop {
            match httparse::parse_chunk_size(&self.held).ok()? {
                httparse::Status::Complete((used, size)) => {
                    self.held.drain(..used);
                    return size.try_into().ok();
                }
                httparse::Status::Partial if self.held.len() > MAX_CHUNK_LINE => return None,
                httparse::Status::Partial => self.more().await?,
            }
        }
    }
}

/// A complete head and its length. `None` if it is not a reply this client
/// reads, `Some(None)` if more is needed.
fn head(bytes: &[u8]) -> Option<Option<(usize, Head)>> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut reply = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(used) = reply.parse(bytes).ok()? else {
        return Some(None);
    };
    let status = reply
        .code
        .filter(|status| reply.version == Some(1) && (200..600).contains(status))?;
    if used > MAX_HEAD {
        return None;
    }
    let values = |name: &str| {
        let named = reply
            .headers
            .iter()
            .filter(|header| header.name.eq_ignore_ascii_case(name));
        named.map(|header| header.value).collect::<Vec<_>>()
    };
    let framing = match (
        &values("content-length")[..],
        &values("transfer-encoding")[..],
    ) {
        ([length], []) => match number(length) {
            Some(length) => Framing::Length(length),
            None => Framing::Unclear,
        },
        ([], [coding]) if coding.eq_ignore_ascii_case(b"chunked") => Framing::Chunked,
        _ => Framing::Unclear,
    };
    let revision = match values("etag")[..] {
        [value] => Revision::new(value),
        _ => None,
    };
    let head = Head {
        status,
        framing,
        revision,
    };
    Some(Some((used, head)))
}

/// Digits only. A sign, as `parse` takes one, is no length.
fn number(value: &[u8]) -> Option<usize> {
    let digits = value.iter().all(u8::is_ascii_digit);
    std::str::from_utf8(value)
        .ok()
        .filter(|_| digits)?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const LIMIT: usize = 64;

    /// Serve these bytes in pieces of `step`, then close or stay silent.
    async fn served(bytes: &[u8], step: usize, open: bool) -> Option<Reply> {
        let (client, mut server) = tokio::io::duplex(1024 * 1024);
        let bytes = bytes.to_vec();
        let peer = async move {
            let mut request = [0; 4];
            server.read_exact(&mut request).await.unwrap();
            assert_eq!(&request, b"ask!");
            for piece in bytes.chunks(step) {
                let _ = server.write_all(piece).await;
                tokio::task::yield_now().await;
            }
            open.then_some(server)
        };
        let deadline = Instant::now() + Duration::from_millis(if open { 50 } else { 5000 });
        tokio::join!(exchange(client, "ask!", LIMIT, deadline), peer).0
    }

    /// The status and body, however the bytes arrive.
    async fn read(text: &str) -> Option<(u16, Option<String>)> {
        let mut seen = Vec::new();
        for step in [1, 7, text.len().max(1)] {
            let reply = served(text.as_bytes(), step, false).await;
            seen.push(reply.map(|r| (r.status, r.body.map(|b| String::from_utf8(b).unwrap()))));
        }
        assert!(seen.windows(2).all(|pair| pair[0] == pair[1]), "{seen:?}");
        seen.pop().unwrap()
    }

    fn body(status: u16, text: &str) -> Option<(u16, Option<String>)> {
        Some((status, Some(text.into())))
    }

    #[tokio::test]
    async fn a_body_has_a_length_or_chunks() {
        assert_eq!(
            read("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello").await,
            body(200, "hello")
        );
        assert_eq!(
            read("HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n").await,
            body(404, "")
        );
        let chunked = "HTTP/1.1 202 Accepted\r\nTransfer-Encoding: Chunked\r\n\r\n";
        let chunks = "4\r\nab\r\n\r\nA;x=y\r\n0123456789\r\n0\r\n\r\n";
        assert_eq!(
            read(&format!("{chunked}{chunks}")).await,
            body(202, "ab\r\n0123456789")
        );
        // Bytes after the end belong to nothing.
        assert_eq!(
            read("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nokHTTP/1.1 500").await,
            body(200, "ok")
        );
    }

    #[tokio::test]
    async fn a_status_holds_without_a_usable_body() {
        for rest in [
            // Cut.
            "Content-Length: 9\r\n\r\nhello",
            "Transfer-Encoding: chunked\r\n\r\n5\r\nhel",
            "Transfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n",
            // Too large, at once or in parts.
            "Content-Length: 65\r\n\r\n",
            "Content-Length: 99999999999999999999999\r\n\r\n",
            "Transfer-Encoding: chunked\r\n\r\n41\r\n",
            "Transfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n",
            "Transfer-Encoding: chunked\r\n\r\n1\r\na\r\n40\r\n",
            // Badly framed.
            "\r\nhello",
            "Content-Length: +5\r\n\r\nhello",
            "Content-Length: 5\r\nContent-Length: 5\r\n\r\nhello",
            "Content-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
            "Transfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n",
            "Transfer-Encoding: chunked\r\n\r\nxyz\r\n",
            "Transfer-Encoding: chunked\r\n\r\n2\r\nabcd\r\n0\r\n\r\n",
        ] {
            let text = format!("HTTP/1.1 400 Bad Request\r\n{rest}");
            assert_eq!(read(&text).await, Some((400, None)), "{rest:?}");
        }
        // The whole body arrives, and one byte decides.
        for (size, fits) in [(LIMIT, true), (LIMIT + 1, false)] {
            let text = "x".repeat(size);
            let expected = Some((400, fits.then(|| text.clone())));
            let length = format!("HTTP/1.1 400 No\r\nContent-Length: {size}\r\n\r\n{text}");
            assert_eq!(read(&length).await, expected);
            let (first, rest) = text.split_at(9);
            let chunked = format!(
                "HTTP/1.1 400 No\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{first}\r\n{:x}\r\n{rest}\r\n0\r\n\r\n",
                rest.len()
            );
            assert_eq!(read(&chunked).await, expected);
        }
        let long = format!(
            "HTTP/1.1 400 No\r\nTransfer-Encoding: chunked\r\n\r\n1;{}",
            "x".repeat(2 * MAX_CHUNK_LINE)
        );
        assert_eq!(read(&long).await, Some((400, None)));
    }

    #[tokio::test]
    async fn a_revision_is_one_strong_etag() {
        let revision = async |lines: &str| {
            let text = format!("HTTP/1.1 200 OK\r\n{lines}Content-Length: 0\r\n\r\n");
            served(text.as_bytes(), 7, false).await.unwrap().revision
        };
        let one = revision("ETag: \"ab12\"\r\n").await;
        assert!(one.is_some());
        assert!(one == revision("etag:  \"ab12\" \r\n").await);
        assert!(one != revision("ETag: \"ab13\"\r\n").await);
        for lines in [
            "",
            "ETag:\r\n",
            "ETag: \"\"\r\n",
            "ETag: \"\r\n",
            "ETag: ab12\r\n",
            "ETag: \"ab12\r\n",
            "ETag: W/\"ab12\"\r\n",
            "ETag: \"ab12\", \"ab13\"\r\n",
            "ETag: \"ab12\"\r\nETag: \"ab12\"\r\n",
        ] {
            assert!(revision(lines).await.is_none(), "{lines:?}");
        }
    }

    #[tokio::test]
    async fn anything_but_a_final_reply_is_no_reply() {
        for text in [
            "",
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n",
            "HTTP/1.1 100 Continue\r\n\r\n",
            "HTTP/1.1 101 Switching Protocols\r\n\r\n",
            "HTTP/1.1 999 Odd\r\n\r\n",
            "HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n",
            "SSH-2.0-OpenSSH\r\n\r\n",
        ] {
            assert_eq!(read(text).await, None, "{text:?}");
        }
        for head in [
            format!("X: {}\r\n", "x".repeat(MAX_HEAD)),
            "X: y\r\n".repeat(MAX_HEADERS + 1),
        ] {
            assert_eq!(read(&format!("HTTP/1.1 200 OK\r\n{head}\r\n")).await, None);
        }
    }

    #[tokio::test]
    async fn a_silent_server_is_left_at_the_deadline() {
        let head = b"HTTP/1.1 400 No\r\nContent-Length: 9\r\n\r\nhel";
        assert!(served(&head[..20], 20, true).await.is_none());
        let reply = served(head, 100, true).await.unwrap();
        assert_eq!((reply.status, reply.body), (400, None));
    }
}
