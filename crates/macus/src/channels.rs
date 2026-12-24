//! The pure Phoenix Channels V2 protocol machine for one `/live` socket session
//! (add-shared-desktop task 2.3), against the pinned Swift `ChannelClient` and the
//! server's `runtime`, `access`, `instances`, `instance` and `LiveSocket` modules.
//! Read-only: the client joins those topics, leaves them and beats; it sends no other
//! event.
//!
//! The adapter owns the socket, the clock and the session lifetime. One machine
//! serves one connection: send the frames [`Channels::subscribe`],
//! [`Channels::leave`] and [`Channels::heartbeat`] return, feed every received text
//! to [`Channels::receive`], and build a fresh machine for each new connection. A
//! topic refused on a connection stays refused until then. Backoff, rejoin
//! scheduling, join timeouts, authorization and transport live outside this machine.

use crate::{
    instance,
    instances::{self, Change},
};
use observation::{InstanceKey, Report};
use serde_json::{Value, json};

/// A read-only topic on `/live` this client may observe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    /// The runtime observer's value; joining needs a bearer credential with `runtime.read`.
    Runtime,
    /// The gateway access records; joining needs the owner-local credential.
    Access,
    /// Every instance; joining needs a client certificate trusted for Incus.
    Instances,
    /// The one instance of [`Channels::watch`], with the same certificate.
    Instance,
}

/// What one socket session delivers, in order. A topic's stream ends on
/// [`Event::Denied`]; [`Event::Retry`] means the joined topic was lost and may be
/// asked for again on this connection.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A runtime value: the join reply or a `status` push.
    Runtime(Value),
    /// A batch of access records, oldest first: the join reply or a `records` push.
    Records(Vec<Value>),
    /// What a join reply or push does to the instance list, or the loss of its topic.
    Instances(Change),
    /// What a join reply or push says about the watched instance, or the loss of its
    /// topic.
    Instance(Report),
    /// The runtime has no first status yet.
    Pending,
    /// The runtime cannot be observed; nothing earlier is current.
    Unavailable,
    /// The server refused the join. The topic is blocked until a new connection.
    Denied(Topic),
    /// The runtime or access topic failed or closed. Rejoin when able.
    Retry,
    /// A payload carries a contract version this client does not support.
    Incompatible(Topic),
    /// The server answered a heartbeat.
    Ack,
}

/// The state of one topic on the current connection.
#[derive(Debug, Default)]
struct TopicState {
    /// The join ref of the join in flight or held while joined; `None` when the topic is
    /// not subscribed.
    join_ref: Option<String>,
    /// Whether the join has been answered successfully.
    joined: bool,
    /// Whether the server refused the join. Blocked until a new connection.
    denied: bool,
}

#[derive(serde::Deserialize)]
struct Message(Option<String>, Option<String>, String, String, Value);

/// The loss of one topic. Losing the instance list or one instance does not end the
/// session.
fn lost(topic: Topic) -> Event {
    match topic {
        Topic::Instances => Event::Instances(Change::Lost),
        Topic::Instance => Event::Instance(Report::Lost),
        _ => Event::Retry,
    }
}

/// Every payload of a topic carries `"v": 1` (design decision 3). A payload with
/// another or no version is a contract this client does not support.
fn compatible(payload: &Value) -> bool {
    payload.get("v").and_then(Value::as_i64) == Some(1)
}

/// A frame as compact JSON text, with the empty object payload this read-only client
/// always sends.
fn frame(join_ref: Option<&str>, r#ref: &str, topic: &str, event: &str) -> String {
    json!([join_ref, r#ref, topic, event, {}]).to_string()
}

fn index(topic: Topic) -> usize {
    match topic {
        Topic::Runtime => 0,
        Topic::Access => 1,
        Topic::Instances => 2,
        Topic::Instance => 3,
    }
}

/// The protocol machine for one `/live` socket session. It knows nothing of sockets,
/// clocks or credentials: it turns asked-for topics and received text into the frames to
/// send and the events delivered. The adapter starts a fresh machine per connection.
#[derive(Debug, Default)]
pub struct Channels {
    topics: [TopicState; 4],
    /// The full name of the instance topic last watched, or empty.
    instance: String,

    heartbeat_ref: Option<String>,
    last_ref: u64,
    protocol_error: bool,
}

impl Channels {
    fn name(&self, topic: Topic) -> &str {
        match topic {
            Topic::Runtime => "runtime",
            Topic::Access => "access",
            Topic::Instances => "instances",
            Topic::Instance => &self.instance,
        }
    }

    fn named(&self, name: &str) -> Option<Topic> {
        [
            Topic::Runtime,
            Topic::Access,
            Topic::Instances,
            Topic::Instance,
        ]
        .into_iter()
        .find(|topic| self.name(*topic) == name)
    }

    /// Asks for one instance and returns its `phx_join` frame, or `None` while another
    /// is watched or if the server accepts no such name.
    pub fn watch(&mut self, key: &InstanceKey) -> Option<String> {
        if self.topics[index(Topic::Instance)].join_ref.is_some() {
            return None;
        }
        self.instance = instance::topic(key)?;
        self.subscribe(Topic::Instance)
    }

    /// Asks for `topic` on the current connection and returns its `phx_join` frame, or
    /// `None` when the topic is already joined or joining, or was refused on this
    /// connection. A refused topic asks again only on a new connection.
    pub fn subscribe(&mut self, topic: Topic) -> Option<String> {
        if self.topics[index(topic)].denied || self.topics[index(topic)].join_ref.is_some() {
            return None;
        }
        let join_ref = self.next_ref();
        self.topics[index(topic)].join_ref = Some(join_ref.clone());
        Some(frame(
            Some(join_ref.as_str()),
            &join_ref,
            self.name(topic),
            "phx_join",
        ))
    }

    /// Leaves `topic` and returns its `phx_leave` frame, or `None` when the topic is not
    /// subscribed. A join in flight is abandoned; its late reply matches nothing.
    pub fn leave(&mut self, topic: Topic) -> Option<String> {
        let join_ref = self.topics[index(topic)].join_ref.clone()?;
        let reference = self.next_ref();
        self.topics[index(topic)].join_ref = None;
        self.topics[index(topic)].joined = false;
        Some(frame(
            Some(join_ref.as_str()),
            &reference,
            self.name(topic),
            "phx_leave",
        ))
    }

    /// Sends the protocol heartbeat and returns its frame, or `None` when the previous
    /// heartbeat went unanswered. The caller treats that as heartbeat loss and
    /// reconnects.
    pub fn heartbeat(&mut self) -> Option<String> {
        if self.heartbeat_ref.is_some() {
            return None;
        }
        let reference = self.next_ref();
        self.heartbeat_ref = Some(reference.clone());
        Some(frame(None, &reference, "phoenix", "heartbeat"))
    }

    /// True while `topic`'s join is in flight, for the caller's join timeout. False once
    /// the join is answered, refused, lost or never asked for.
    pub fn joining(&self, topic: Topic) -> bool {
        let state = &self.topics[index(topic)];
        state.join_ref.is_some() && !state.joined
    }

    /// True once the server sent a frame that is not Channels V2. The session cannot
    /// continue; the caller stops using the incompatible session.
    pub fn protocol_error(&self) -> bool {
        self.protocol_error
    }

    /// Reads one text frame from the connection and returns what it delivers. Well
    /// formed frames that are irrelevant — another topic, an unknown or already answered
    /// ref, a mismatched join ref, a reply before its join — deliver nothing. A frame
    /// that is not Channels V2 marks the session broken and delivers nothing.
    pub fn receive(&mut self, text: &str) -> Option<Event> {
        let Ok(Message(join, reference, name, event, payload)) = serde_json::from_str(text) else {
            self.protocol_error = true;
            return None;
        };
        if !payload.is_object() {
            self.protocol_error = true;
            return None;
        }
        if name == "phoenix"
            && event == "phx_reply"
            && join.is_none()
            && reference.is_some()
            && reference == self.heartbeat_ref
        {
            self.heartbeat_ref = None;
            return Some(if payload["status"] == "ok" {
                Event::Ack
            } else {
                Event::Retry
            });
        }
        let topic = self.named(&name)?;
        let state = &mut self.topics[index(topic)];
        let active = state.join_ref.as_deref()?;
        // The same instance can be watched twice in a row, so its messages must name
        // their join. The server always does.
        if join.as_deref().is_some_and(|j| j != active)
            || (topic == Topic::Instance && join.is_none())
        {
            return None;
        }
        let reply = event == "phx_reply";
        let data = if reply {
            if state.joined
                || reference.as_deref() != Some(active)
                || join.as_deref() != Some(active)
            {
                return None;
            }
            if payload["status"] != "ok" {
                state.join_ref = None;
                match (topic, payload["response"]["reason"].as_str()) {
                    (_, Some("unavailable")) => return Some(lost(topic)),
                    (Topic::Instances, Some("unauthorized")) => {}
                    // A server without the topic.
                    (Topic::Instances | Topic::Instance, Some("unmatched topic")) => {
                        return Some(Event::Incompatible(topic));
                    }
                    // The channel failed. Only the server's own answer says
                    // that it does not trust this app.
                    (Topic::Instances, _) => return Some(lost(topic)),
                    (Topic::Instance, reason) => {
                        return Some(Event::Instance(match reason {
                            Some("watch_limit") => Report::Busy,
                            Some("invalid_topic") => Report::BadName,
                            Some("unauthorized") => Report::Refused,
                            _ => Report::Lost,
                        }));
                    }
                    _ => {}
                }
                state.denied = true;
                return Some(Event::Denied(topic));
            }
            state.joined = true;
            payload.get("response").cloned().unwrap_or_default()
        } else {
            if !state.joined {
                return None;
            }
            if matches!(event.as_str(), "phx_error" | "phx_close") {
                *state = TopicState::default();
                return Some(lost(topic));
            }
            if !matches!(
                (topic, event.as_str()),
                (Topic::Runtime, "status" | "unavailable")
                    | (Topic::Access, "records")
                    | (Topic::Instances, "upsert" | "remove" | "unavailable")
                    | (Topic::Instance, "snapshot" | "unavailable")
            ) {
                return None;
            }
            payload
        };
        if !compatible(&data) {
            return Some(Event::Incompatible(topic));
        }
        match topic {
            Topic::Runtime if event == "unavailable" || data.get("unavailable").is_some() => {
                Some(Event::Unavailable)
            }
            Topic::Runtime if data["pending"] == true => Some(Event::Pending),
            Topic::Runtime => Some(Event::Runtime(data)),
            Topic::Access => match data["records"].as_array() {
                Some(rows) => Some(Event::Records(rows.clone())),
                None => Some(Event::Incompatible(topic)),
            },
            Topic::Instances => {
                let push = (!reply).then_some(event.as_str());
                match instances::change(push, &data) {
                    Some(change) => Some(Event::Instances(change)),
                    None => Some(Event::Incompatible(topic)),
                }
            }
            Topic::Instance => {
                let push = (!reply).then_some(event.as_str());
                match instance::report(push, &data) {
                    Some(report) => Some(Event::Instance(report)),
                    None => Some(Event::Incompatible(topic)),
                }
            }
        }
    }

    /// The next outgoing ref, starting at 1 as recorded.
    fn next_ref(&mut self) -> String {
        self.last_ref += 1;
        self.last_ref.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runtime joined on ref 1 with a compatible value reply.
    fn joined_runtime() -> Channels {
        let mut channels = Channels::default();
        assert_eq!(
            channels.subscribe(Topic::Runtime).as_deref(),
            Some("[\"1\",\"1\",\"runtime\",\"phx_join\",{}]")
        );
        assert_eq!(
            channels.receive(
                "[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":1}}]"
            ),
            Some(Event::Runtime(json!({"v": 1})))
        );
        channels
    }

    #[test]
    fn replay_pinned_frames_without_sending_unrelated_topics() {
        let fixture: Value =
            serde_json::from_str(include_str!("../tests/fixtures/live-frames.json")).unwrap();
        let mut c = Channels::default();
        let mut events = vec![];
        for step in fixture["steps"].as_array().unwrap() {
            if let Some(wire) = step["send"].as_str() {
                let request: Value = serde_json::from_str(wire).unwrap();
                let sent = match (request[2].as_str().unwrap(), request[3].as_str().unwrap()) {
                    ("phoenix", "heartbeat") => c.heartbeat(),
                    ("runtime", "phx_join") => c.subscribe(Topic::Runtime),
                    ("runtime", "phx_leave") => c.leave(Topic::Runtime),
                    // The Swift exchange also probes two unsupported topics.
                    // Consume their sequence numbers without ever sending them.
                    _ => {
                        c.next_ref();
                        continue;
                    }
                };
                assert_eq!(sent.as_deref(), Some(wire));
            }
            for text in step["receive"].as_array().unwrap() {
                if let Some(event) = c.receive(text.as_str().unwrap()) {
                    events.push(event);
                }
            }
        }
        assert_eq!(
            events,
            [
                Event::Ack,
                Event::Unavailable,
                Event::Unavailable,
                Event::Unavailable,
                Event::Retry,
                Event::Unavailable
            ]
        );
    }

    #[test]
    fn replies_require_the_matching_topic_and_join_ref() {
        let mut c = Channels::default();
        c.subscribe(Topic::Runtime);
        for (join, topic) in [("1", "access"), ("5", "runtime")] {
            assert_eq!(
                c.receive(
                    &json!([join,"1",topic,"phx_reply",{"status":"ok","response":{"v":1}}])
                        .to_string()
                ),
                None
            );
            assert!(c.joining(Topic::Runtime));
        }
        assert_eq!(c.receive(&json!(["1","1","runtime","phx_reply",{"status":"error","response":{"reason":"unavailable"}}]).to_string()),Some(Event::Retry));
    }

    #[test]
    fn a_refused_join_blocks_the_topic_until_a_new_connection() {
        let mut channels = Channels::default();
        assert_eq!(
            channels.subscribe(Topic::Runtime).as_deref(),
            Some("[\"1\",\"1\",\"runtime\",\"phx_join\",{}]")
        );
        assert_eq!(
            channels.receive("[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"error\",\"response\":{\"reason\":\"unauthorized\"}}]"),
            Some(Event::Denied(Topic::Runtime))
        );
        assert!(!channels.joining(Topic::Runtime));
        // The refused topic is not joined again on this connection; other topics and the
        // heartbeat are unaffected.
        assert_eq!(channels.subscribe(Topic::Runtime), None);
        assert_eq!(channels.leave(Topic::Runtime), None);
        assert!(channels.subscribe(Topic::Access).is_some());
        assert!(channels.heartbeat().is_some());
        // A new connection is a fresh machine; the credential may be new.
        let mut next = Channels::default();
        assert!(next.subscribe(Topic::Runtime).is_some());
    }

    #[test]
    fn an_unanswered_heartbeat_blocks_the_next_one() {
        let mut channels = Channels::default();
        assert_eq!(
            channels.heartbeat().as_deref(),
            Some("[null,\"1\",\"phoenix\",\"heartbeat\",{}]")
        );
        // The next heartbeat is due with no answer to this one.
        assert_eq!(channels.heartbeat(), None);
        assert_eq!(
            channels.receive(
                "[null,\"1\",\"phoenix\",\"phx_reply\",{\"status\":\"ok\",\"response\":{}}]"
            ),
            Some(Event::Ack)
        );
        assert_eq!(
            channels.heartbeat().as_deref(),
            Some("[null,\"2\",\"phoenix\",\"heartbeat\",{}]")
        );
        assert_eq!(channels.heartbeat(), None);
    }

    #[test]
    fn out_of_order_and_wrong_topic_frames_deliver_nothing() {
        let mut channels = joined_runtime();
        for frame in [
            // A reply nobody asked for.
            "[\"1\",\"9\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":1}}]",
            // A push of another join.
            "[\"7\",null,\"runtime\",\"status\",{\"v\":1,\"stale\":true}]",
            // A push of a topic this session never joined.
            "[\"1\",null,\"access\",\"records\",{\"v\":1,\"records\":[]}]",
            // The join reply again, after its ref was answered.
            "[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":1}}]",
            // A channel failure of another join.
            "[\"7\",\"7\",\"runtime\",\"phx_error\",{\"reason\":\"crash\"}]",
        ] {
            assert_eq!(channels.receive(frame), None, "{frame}");
        }
        assert_eq!(
            channels.receive("[\"1\",null,\"runtime\",\"status\",{\"v\":1,\"n\":1}]"),
            Some(Event::Runtime(json!({"v": 1, "n": 1})))
        );
        assert_eq!(
            channels.receive("[null,null,\"runtime\",\"status\",{\"v\":1,\"n\":2}]"),
            Some(Event::Runtime(json!({"v": 1, "n": 2})))
        );

        // A push before the join is answered is ignored, and so is a failure before it.
        let mut joining = Channels::default();
        joining.subscribe(Topic::Runtime).expect("join frame");
        assert_eq!(
            joining.receive("[\"1\",null,\"runtime\",\"status\",{\"v\":1}]"),
            None
        );
        assert_eq!(
            joining.receive("[\"1\",\"1\",\"runtime\",\"phx_error\",{}]"),
            None
        );
    }

    #[test]
    fn access_delivers_the_join_records_and_pushes() {
        let mut channels = Channels::default();
        assert_eq!(
            channels.subscribe(Topic::Access).as_deref(),
            Some("[\"1\",\"1\",\"access\",\"phx_join\",{}]")
        );
        assert_eq!(
            channels.receive("[\"1\",\"1\",\"access\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":1,\"records\":[{\"seq\":1}]}}]"),
            Some(Event::Records(vec![json!({"seq": 1})]))
        );
        assert_eq!(
            channels.receive("[\"1\",null,\"access\",\"records\",{\"v\":1,\"records\":[{\"seq\":2},{\"seq\":3}]}]"),
            Some(Event::Records(vec![json!({"seq": 2}), json!({"seq": 3})]))
        );
        // A malformed batch cannot be reported as an empty history.
        assert_eq!(
            channels.receive("[\"1\",null,\"access\",\"records\",{\"v\":1}]"),
            Some(Event::Incompatible(Topic::Access))
        );
        assert_eq!(
            channels.leave(Topic::Access).as_deref(),
            Some("[\"1\",\"2\",\"access\",\"phx_leave\",{}]")
        );
    }

    #[test]
    fn the_runtime_join_reply_selects_its_shape() {
        let mut channels = Channels::default();
        channels.subscribe(Topic::Runtime).expect("join frame");
        assert_eq!(
            channels.receive("[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"pending\":true,\"v\":1}}]"),
            Some(Event::Pending)
        );
        assert_eq!(
            channels.receive(
                "[\"1\",null,\"runtime\",\"status\",{\"v\":1,\"status\":\"ready\",\"incus\":{}}]"
            ),
            Some(Event::Runtime(
                json!({"v": 1, "status": "ready", "incus": {}})
            ))
        );
    }

    #[test]
    fn a_payload_without_the_supported_version_is_incompatible() {
        let mut channels = Channels::default();
        channels.subscribe(Topic::Runtime).expect("join frame");
        assert_eq!(
            channels.receive("[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":2,\"status\":\"ready\"}}]"),
            Some(Event::Incompatible(Topic::Runtime))
        );

        let mut channels = joined_runtime();
        assert_eq!(
            channels.receive("[\"1\",null,\"runtime\",\"status\",{\"status\":\"ready\"}]"),
            Some(Event::Incompatible(Topic::Runtime))
        );
        assert_eq!(
            channels.receive("[\"1\",null,\"runtime\",\"status\",{\"v\":0,\"status\":\"ready\"}]"),
            Some(Event::Incompatible(Topic::Runtime))
        );
    }

    #[test]
    fn leaving_while_joining_ignores_the_late_reply() {
        let mut channels = Channels::default();
        assert_eq!(
            channels.subscribe(Topic::Runtime).as_deref(),
            Some("[\"1\",\"1\",\"runtime\",\"phx_join\",{}]")
        );
        assert!(channels.joining(Topic::Runtime));
        assert_eq!(
            channels.leave(Topic::Runtime).as_deref(),
            Some("[\"1\",\"2\",\"runtime\",\"phx_leave\",{}]")
        );
        assert!(!channels.joining(Topic::Runtime));
        assert_eq!(channels.leave(Topic::Runtime), None);
        // The late join reply matches nothing and delivers nothing.
        assert_eq!(
            channels.receive(
                "[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":1}}]"
            ),
            None
        );
        // The topic may be asked for again with a fresh ref.
        assert_eq!(
            channels.subscribe(Topic::Runtime).as_deref(),
            Some("[\"3\",\"3\",\"runtime\",\"phx_join\",{}]")
        );
        assert!(channels.joining(Topic::Runtime));
    }

    #[test]
    fn joining_is_true_only_while_the_join_is_in_flight() {
        let mut channels = Channels::default();
        assert!(!channels.joining(Topic::Runtime));
        channels.subscribe(Topic::Runtime).expect("join frame");
        assert!(channels.joining(Topic::Runtime));
        // Asking again while joining changes nothing.
        assert_eq!(channels.subscribe(Topic::Runtime), None);
        channels
            .receive("[\"1\",\"1\",\"runtime\",\"phx_reply\",{\"status\":\"ok\",\"response\":{\"v\":1}}]")
            .expect("join reply");
        assert!(!channels.joining(Topic::Runtime));
        assert!(!channels.joining(Topic::Access));
    }

    #[test]
    fn a_frame_that_is_not_channels_v2_marks_the_session_broken() {
        for text in [
            "",
            "{}",
            "[]",
            "[null,\"1\",\"phoenix\",\"heartbeat\"]",
            "[null,1,\"phoenix\",\"heartbeat\",{}]",
            "[null,\"1\",\"phoenix\",\"heartbeat\",[]]",
            "[null,\"1\",null,\"heartbeat\",{}]",
        ] {
            let mut channels = Channels::default();
            assert!(!channels.protocol_error());
            assert_eq!(channels.receive(text), None, "{text}");
            assert!(channels.protocol_error(), "{text}");
        }
    }
}
