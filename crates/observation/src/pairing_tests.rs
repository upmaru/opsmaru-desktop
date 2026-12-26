use super::*;
use Access::*;
use std::time::Duration;

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

const NOW: u64 = 1_000;

fn grant(access: Access) -> Grant {
    Grant {
        access,
        expires: at(NOW + 1),
        active: true,
        in_file: true,
    }
}

fn standing(grants: &[Grant]) -> Standing {
    let grants: Grants = grants.iter().map(|g| (Agent::Codex, *g)).collect();
    for other in [Agent::ClaudeCode, Agent::Other] {
        assert_eq!(grants.standing(other, at(NOW)), Standing::NoAccess);
    }
    grants.standing(Agent::Codex, at(NOW))
}

fn has(access: Access, earlier: Option<Access>) -> Standing {
    Standing::HasAccess {
        access,
        expires: at(NOW + 1),
        earlier,
    }
}

#[test]
fn an_agent_has_the_access_of_the_token_in_its_file() {
    let loose = |access| Grant {
        in_file: false,
        ..grant(access)
    };
    let expired = |access| Grant {
        expires: at(NOW),
        ..grant(access)
    };
    let revoked = |access| Grant {
        active: false,
        ..grant(access)
    };
    for (grants, expected) in [
        (vec![], Standing::NoAccess),
        (vec![grant(LookOnly)], has(LookOnly, None)),
        (vec![grant(Changes)], has(Changes, None)),
        // The product expires a token later than its time.
        (vec![expired(Changes)], Standing::Ended),
        (vec![revoked(Changes)], Standing::Ended),
        // The file is gone, so the agent has nothing to use.
        (vec![loose(LookOnly)], Standing::Elsewhere(LookOnly)),
        // A replacement that was not finished, at both moments.
        (
            vec![loose(Changes), grant(LookOnly)],
            has(LookOnly, Some(Changes)),
        ),
        (
            vec![grant(LookOnly), loose(Changes)],
            has(LookOnly, Some(Changes)),
        ),
        // The owner revoked the token in the file by its ID.
        (
            vec![loose(Changes), revoked(LookOnly)],
            Standing::Elsewhere(Changes),
        ),
        // The widest of several counts.
        (
            vec![loose(LookOnly), loose(Changes), loose(LookOnly)],
            Standing::Elsewhere(Changes),
        ),
        // An earlier token that no longer works is no news.
        (
            vec![
                Grant {
                    active: false,
                    ..loose(Changes)
                },
                grant(LookOnly),
            ],
            has(LookOnly, None),
        ),
    ] {
        assert_eq!(standing(&grants), expected, "{grants:?}");
    }
}

#[test]
fn access_ends_with_its_time() {
    let grants: Grants = [(Agent::Other, grant(Changes))].into_iter().collect();
    let expires = at(NOW + 1);
    let has = Standing::HasAccess {
        access: Changes,
        expires,
        earlier: None,
    };
    assert_eq!(grants.standing(Agent::Other, at(NOW)), has);
    assert_eq!(grants.standing(Agent::Other, expires), Standing::Ended);
}

#[test]
fn a_change_belongs_to_one_agent() {
    let mut grants: Grants = [
        (Agent::ClaudeCode, grant(LookOnly)),
        (Agent::Codex, grant(LookOnly)),
        (
            Agent::ClaudeCode,
            Grant {
                in_file: false,
                ..grant(LookOnly)
            },
        ),
    ]
    .into_iter()
    .collect();
    grants.replace(Agent::ClaudeCode, grant(Changes));
    let now = at(NOW);
    assert_eq!(grants.standing(Agent::ClaudeCode, now), has(Changes, None));
    assert_eq!(grants.standing(Agent::Codex, now), has(LookOnly, None));
    grants.remove(Agent::ClaudeCode);
    assert_eq!(grants.standing(Agent::ClaudeCode, now), Standing::NoAccess);
    assert_eq!(grants.standing(Agent::Codex, now), has(LookOnly, None));
}
