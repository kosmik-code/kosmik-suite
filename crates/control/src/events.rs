//! Turns Streamer.bot packets into the few shapes the docks and overlays understand.
//! Field names were read from Streamer.bot 1.0.7; older spellings are accepted too.

use serde_json::{Map, Value, json};

/// Asked for only when the running Streamer.bot lists them.
const WANTED: [(&str, &[&str]); 9] = [
    ("Twitch", &["ChatMessage", "ChatMessageDeleted", "ChatCleared", "UserTimedOut", "UserBanned", "Follow", "Sub", "ReSub",
        "GiftSub", "GiftBomb", "Cheer", "Raid", "RewardRedemption", "StreamOnline", "StreamOffline", "StreamUpdate",
        "ViewerCountUpdate", "AdRun", "BroadcasterChatConnected", "BroadcasterChatDisconnected",
        "BroadcasterEventSubConnected", "BroadcasterEventSubDisconnected"]),
    ("Kick", &["ChatMessage", "UserTimedOut", "UserBanned", "Follow", "Subscription", "Resubscription", "GiftSubscription",
        "MassGiftSubscription", "KicksGifted", "RewardRedemption", "StreamOnline", "StreamOffline", "ChannelUpdate",
        "ViewerCountUpdate", "BroadcasterChatConnected", "BroadcasterChatDisconnected"]),
    ("YouTube", &["Message", "MessageDeleted", "UserTimedout", "UserTimedOut", "UserBanned", "SuperChat", "SuperSticker",
        "NewSponsor", "MemberMileStone", "MembershipGift", "NewSubscriber", "StatisticsUpdated", "BroadcastStarted",
        "BroadcastEnded", "BroadcastMonitoringStarted", "BroadcastMonitoringEnded", "BroadcastAdded", "BroadcastRemoved",
        "BroadcastUpdated"]),
    ("StreamElements", &["Tip"]),
    ("Streamlabs", &["Donation"]),
    ("Kofi", &["Donation"]),
    ("TipeeeStream", &["Donation"]),
    ("Obs", &["StreamingStarted", "StreamingStopped"]),
    ("General", &["Custom"]),
];

pub fn subscriptions(available: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    for (key, list) in available.as_object().into_iter().flatten() {
        let Some((_, wanted)) = WANTED.iter().find(|(s, _)| s.eq_ignore_ascii_case(key)) else { continue };
        let names: Vec<&Value> = list.as_array().into_iter().flatten()
            .filter(|n| n.as_str().is_some_and(|n| wanted.contains(&n))).collect();
        if !names.is_empty() {
            out.insert(key.clone(), json!(names));
        }
    }
    out
}

#[derive(Debug, PartialEq)]
pub enum Signal {
    /// A chat message or a follow/sub/raid row.
    Item(Value),
    Delete(String),
    /// Everything one person wrote (timeout or ban).
    Purge { source: String, id: String, login: String },
    Clear(String),
    /// Connection, live state or viewers of one platform.
    Platform(String, Value),
    /// Current title and category of one platform.
    Info(String, Value),
    Streaming(bool),
    Ad(i64),
    /// The YouTube broadcast list changed.
    Broadcasts,
}

/// First non-empty value among dotted paths, as text.
fn pick(v: &Value, paths: &[&str]) -> String {
    for path in paths {
        let found = path.split('.').fold(v, |v, k| &v[k]);
        match found {
            Value::String(s) if !s.is_empty() => return s.clone(),
            Value::Number(n) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}
fn count(v: &Value, paths: &[&str]) -> Option<i64> {
    pick(v, paths).parse::<f64>().ok().map(|n| n as i64)
}
fn yes(v: &Value, paths: &[&str]) -> bool {
    paths.iter().any(|p| p.split('.').fold(v, |v, k| &v[k]) == &json!(true))
}

/// A profile picture, wherever this platform puts it. Twitch chat has none.
fn picture(v: &Value) -> String {
    let found = pick(v, &["profileImageUrl", "profilePicture", "user.profileImageUrl", "user.profilePicture", "sender.profilePicture", "avatar"]);
    if found.starts_with("https://") && found.len() < 500 { found } else { String::new() }
}

fn chat(source: &str, data: &Value, now: i64) -> Option<Value> {
    // 1.0.7 puts the fields on data; earlier versions nested them under data.message.
    let m = if data["message"].is_object() { &data["message"] } else { data };
    let text = pick(m, &["message", "content", "text", "displayMessage"]);
    if text.is_empty() {
        return None;
    }
    let both = json!({ "d": data, "m": m });
    let id = if source == "YouTube" {
        pick(&both, &["d.eventId", "m.id", "m.messageId", "d.messageId"])
    } else {
        pick(&both, &["m.messageId", "m.msgId", "d.eventId", "m.id"])
    };
    let user = [&data["user"], &m["user"], &data["sender"], &data["author"]].into_iter().find(|u| u.is_object()).unwrap_or(m);
    let author = pick(user, &["name", "displayName", "username", "userName", "login"]);
    let role = pick(user, &["role"]).to_lowercase();
    let key = if id.is_empty() { format!("{source}/local-{}", uuid::Uuid::new_v4()) } else { format!("{source}/{id}") };
    let mut item = json!({
        "kind": "chat", "key": key, "id": id, "source": source, "at": now, "text": text,
        "author": if author.is_empty() { "Viewer".into() } else { author },
        "userId": pick(user, &["id", "userId"]), "login": pick(user, &["login", "username", "userName"]),
        "picture": picture(user),
        "color": pick(&json!({ "u": user, "m": m }), &["u.color", "u.chatColor", "m.color"]),
        "mod": yes(user, &["isModerator", "isMod"]) || role == "3" || role == "moderator",
        "owner": yes(user, &["isBroadcaster", "isOwner"]) || role == "4" || role == "broadcaster",
        "sub": yes(user, &["isSubscribed", "subscribed", "isSubscriber", "isSponsor", "isMember"]) || user["badges"].as_array().into_iter().flatten()
            .any(|b| b["name"].as_str().or(b["type"].as_str()).is_some_and(|n| ["subscriber", "founder", "vip", "og"].contains(&n.to_lowercase().as_str()))),
        "first": yes(data, &["meta.firstMessage", "message.firstMessage", "firstMessage"]),
        "highlight": yes(data, &["meta.isHighlighted", "message.isHighlighted", "isHighlighted"]),
        "test": yes(data, &["isTest", "message.isTest"])
    });
    let emotes = if m["emotes"].is_array() { &m["emotes"] } else { &data["emotes"] };
    for (k, v) in [("emotes", emotes), ("badges", &user["badges"])] {
        if v.is_array() {
            item[k] = v.clone();
        }
    }
    let replied = pick(data, &["reply.msgBody", "reply.text", "reply.message", "reply.parentMessageBody", "message.reply.msgBody"]);
    if !replied.is_empty() {
        item["reply"] = json!({
            "author": pick(data, &["reply.userName", "reply.user.name", "reply.name", "reply.parentUserName", "message.reply.userName"]),
            "text": replied
        });
    }
    Some(item)
}

fn event(source: &str, kind: &str, data: &Value, now: i64) -> Option<Value> {
    let from_raid = &["from_broadcaster_user_name", "from_broadcaster_user_login", "user.name"][..];
    let person = &["user.name", "user.login", "user_name", "sender.name", "username", "from", "name"][..];
    let (what, who) = match (source, kind) {
        // Twitch names the follower targetUser; fall back in case another version uses user.
        ("Twitch", "Follow") => ("follow", &["targetUser.name", "user.name", "user_name"][..]),
        (_, "Follow") => ("follow", person),
        (_, "NewSubscriber") => ("subscriber", person),
        (_, "Sub" | "Subscription") => ("sub", person),
        (_, "ReSub" | "Resubscription") => ("resub", person),
        // A gift bomb already has its own row.
        (_, "GiftSub") if yes(data, &["fromCommunitySubGift"]) => return None,
        (_, "GiftSub" | "GiftSubscription" | "GiftBomb" | "MassGiftSubscription" | "MembershipGift") => ("gift", person),
        (_, "Cheer") => ("cheer", person),
        (_, "KicksGifted") => ("kicks", person),
        (_, "Raid") => ("raid", from_raid),
        (_, "RewardRedemption") => ("reward", person),
        (_, "SuperChat" | "SuperSticker") => ("superchat", person),
        (_, "NewSponsor") => ("member", person),
        (_, "MemberMileStone") => ("milestone", person),
        (_, "Tip" | "Donation") => ("tip", person),
        _ => return None,
    };
    let author = pick(data, who);
    let amount = match what {
        "superchat" => pick(data, &["amount"]),
        "tip" => {
            let shown = pick(data, &["formattedAmount"]);
            if shown.is_empty() { format!("{} {}", pick(data, &["amount"]), pick(data, &["currency"])).trim().into() } else { shown }
        }
        _ => String::new(),
    };
    let n = match what {
        "cheer" => count(data, &["bits"]),
        "kicks" => count(data, &["gift.amount"]),
        "raid" => count(data, &["viewers"]),
        "gift" => data["recipients"].as_array().map(|r| r.len() as i64).filter(|n| *n > 0)
            .or_else(|| count(data, &["total", "count"])).or(Some(1)),
        "resub" => count(data, &["cumulativeMonths", "cumulative_months", "duration", "user.monthsSubscribed"]),
        "milestone" => count(data, &["months"]),
        _ => None,
    };
    let id = pick(data, &["eventId", "messageId", "id"]);
    let id = if id.is_empty() { uuid::Uuid::new_v4().to_string() } else { id };
    // Donation services aren't chat platforms; the row still says where it came from.
    Some(json!({
        "kind": "event", "key": format!("{source}/{kind}/{id}"), "source": source, "at": now, "type": what,
        "author": author, "count": n, "amount": amount,
        "userId": pick(data, &["targetUser.id", "user.id", "user_id", "from_broadcaster_user_id"]),
        "login": pick(data, &["from_broadcaster_user_login", "user.login", "targetUser.login"]),
        "picture": picture(data),
        "anonymous": yes(data, &["isAnonymous", "anonymous"]),
        "text": pick(data, &["text", "message", "user_input", "gift.message"]),
        "label": pick(data, &["reward.title", "gift.name", "levelName"]),
        "test": yes(data, &["isTest", "is_test"])
    }))
}

pub fn read(source: &str, kind: &str, data: &Value, now: i64) -> Vec<Signal> {
    let Some(source) = WANTED.iter().map(|(s, _)| *s).find(|s| s.eq_ignore_ascii_case(source)) else { return vec![] };
    let own = || source.to_string();
    let platform = |v: Value| vec![Signal::Platform(source.to_string(), v)];
    let test = yes(data, &["isTest", "is_test"]);
    match (source, kind) {
        (_, "ChatMessage" | "Message") => chat(source, data, now).map(Signal::Item).into_iter().collect(),
        (_, "ChatMessageDeleted" | "MessageDeleted") => {
            // eventId names the deletion itself on YouTube, so it is never used here.
            let id = pick(data, &["deletedMessageId", "targetMessageId", "messageId", "message.id"]);
            if id.is_empty() { vec![] } else { vec![Signal::Delete(format!("{source}/{id}"))] }
        }
        (_, "UserTimedOut" | "UserTimedout" | "UserBanned") => {
            let (id, login) = (
                pick(data, &["targetUser.id", "target_user_id", "user.id", "user_id"]),
                pick(data, &["targetUser.login", "targetUser.name", "user.login", "user.name", "user_login"]),
            );
            if test || (id.is_empty() && login.is_empty()) { vec![] } else { vec![Signal::Purge { source: own(), id, login }] }
        }
        (_, "ChatCleared") => vec![Signal::Clear(own())],
        ("Obs", "StreamingStarted") => vec![Signal::Streaming(true)],
        ("Obs", "StreamingStopped") => vec![Signal::Streaming(false)],
        (_, "StreamOnline") if !test => platform(json!({ "live": true })),
        (_, "StreamOffline") if !test => platform(json!({ "live": false, "viewers": null })),
        ("YouTube", "BroadcastStarted") if !test => vec![Signal::Platform(own(), json!({ "live": true })), Signal::Broadcasts],
        ("YouTube", "BroadcastEnded") if !test => vec![Signal::Platform(own(), json!({ "live": false, "viewers": null })), Signal::Broadcasts],
        (_, "ViewerCountUpdate" | "StatisticsUpdated") => match count(data, &["viewerCount", "viewers", "concurrentViewers"]) {
            Some(n) if n > 0 => platform(json!({ "viewers": n, "viewersAt": now, "live": true })),
            Some(n) => platform(json!({ "viewers": n, "viewersAt": now })),
            None => vec![],
        },
        (_, "BroadcasterChatConnected" | "BroadcasterEventSubConnected") => platform(json!({ "connected": true })),
        (_, "BroadcasterChatDisconnected" | "BroadcasterEventSubDisconnected") => platform(json!({ "connected": false })),
        ("Twitch", "StreamUpdate") => vec![Signal::Info(own(), json!({ "title": pick(data, &["status"]), "category": pick(data, &["game.name"]), "art": pick(data, &["game.id", "gameId"]) }))],
        ("Kick", "ChannelUpdate") => vec![Signal::Info(own(), json!({ "title": pick(data, &["title"]), "category": pick(data, &["categoryName"]), "art": pick(data, &["categoryThumbnail"]) }))],
        ("Twitch", "AdRun") => count(data, &["length_seconds", "duration"]).filter(|_| !test).map(Signal::Ad).into_iter().collect(),
        ("YouTube", k) if k.starts_with("Broadcast") => vec![Signal::Broadcasts],
        _ => event(source, kind, data, now).map(Signal::Item).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(source: &str, kind: &str, data: Value) -> Signal {
        let mut found = read(source, kind, &data, 5);
        assert_eq!(found.len(), 1, "{source}.{kind}");
        found.remove(0)
    }
    fn item(source: &str, kind: &str, data: Value) -> Value {
        match one(source, kind, data) {
            Signal::Item(v) => v,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn asks_only_for_events_this_streamer_bot_lists() {
        let got = subscriptions(&json!({"twitch":["ChatMessage","Whisper"],"YouTube":["UserTimedout","MessageDeleted"],"Kick":[],"Midi":["Message"]}));
        assert_eq!(Value::Object(got), json!({"twitch":["ChatMessage"],"YouTube":["UserTimedout","MessageDeleted"]}));
    }

    #[test]
    fn chat_keeps_what_replies_and_moderation_need() {
        let m = item("Twitch", "ChatMessage", json!({
            "user":{"id":"7","login":"alex","name":"Alex","role":3,"color":"#ff0000","badges":[{"name":"moderator"}]},
            "messageId":"m1","text":"¿hola?","meta":{"firstMessage":true,"isHighlighted":true},"isTest":false}));
        assert_eq!((m["key"].as_str(), m["userId"].as_str(), m["login"].as_str()), (Some("Twitch/m1"), Some("7"), Some("alex")));
        assert!(m["mod"] == true && m["first"] == true && m["highlight"] == true && m["test"] == false);
        let old = item("Twitch", "ChatMessage", json!({"message":{"msgId":"42","displayName":"Alex","message":"hello"}}));
        assert_eq!((old["key"].as_str(), old["author"].as_str(), old["text"].as_str()), (Some("Twitch/42"), Some("Alex"), Some("hello")));
        let kick = item("Kick", "ChatMessage", json!({"messageId":"k","text":"x","user":{"id":9,"name":"Bob","isModerator":true,"profilePicture":"https://files.kick.com/a.webp"}}));
        assert_eq!((&kick["userId"], &kick["picture"], &m["picture"]), (&json!("9"), &json!("https://files.kick.com/a.webp"), &json!("")));
        assert!(kick["mod"] == true);
        assert!(read("Twitch", "ChatMessage", &json!({"messageId":"1"}), 0).is_empty());
    }

    #[test]
    fn youtube_deletion_points_at_the_message_not_at_itself() {
        let chat = item("YouTube", "Message", json!({"eventId":"abc","message":"hi","user":{"id":"u","name":"A"}}));
        assert_eq!(one("YouTube", "MessageDeleted", json!({"eventId":"zzz","deletedMessageId":"abc"})), Signal::Delete(chat["key"].as_str().unwrap().into()));
        assert!(read("YouTube", "MessageDeleted", &json!({"eventId":"zzz"}), 0).is_empty());
    }

    #[test]
    fn bans_name_the_target_and_never_the_moderator() {
        let data = json!({"targetUser":{"id":"1","login":"troll"},"moderator":{"id":"2"},"user":{"id":"2"}});
        assert_eq!(one("Twitch", "UserBanned", data), Signal::Purge { source: "Twitch".into(), id: "1".into(), login: "troll".into() });
        let data = json!({"user":{"id":3,"name":"Troll"},"moderator":{"id":2}});
        assert_eq!(one("Kick", "UserTimedOut", data), Signal::Purge { source: "Kick".into(), id: "3".into(), login: "Troll".into() });
        // Without a target nothing is removed, instead of everything.
        assert!(read("YouTube", "UserBanned", &json!({"moderator":{"id":"2"}}), 0).is_empty());
    }

    #[test]
    fn support_events_carry_who_and_how_much() {
        let raid = item("Twitch", "Raid", json!({"from_broadcaster_user_name":"Ana","from_broadcaster_user_login":"ana","viewers":42}));
        assert_eq!((raid["type"].as_str(), raid["author"].as_str(), raid["count"].as_i64(), raid["login"].as_str()), (Some("raid"), Some("Ana"), Some(42), Some("ana")));
        assert_eq!(item("Kick", "MassGiftSubscription", json!({"user":{"name":"B"},"recipients":[{},{},{}]}))["count"], 3);
        assert!(read("Twitch", "GiftSub", &json!({"user":{"name":"B"},"fromCommunitySubGift":true}), 0).is_empty());
        assert_eq!(item("YouTube", "SuperChat", json!({"user":{"name":"C"},"amount":"ARS 500","message":"grande"}))["amount"], "ARS 500");
        assert_eq!(item("StreamElements", "Tip", json!({"username":"D","amount":5.5,"currency":"USD"}))["amount"], "5.5 USD");
        assert_eq!(item("Twitch", "Follow", json!({"targetUser":{"name":"E"},"broadcaster":{"name":"me"}}))["author"], "E");
    }

    #[test]
    fn viewer_counts_mean_live_only_when_somebody_watches() {
        assert_eq!(one("Kick", "ViewerCountUpdate", json!({"viewerCount":0})), Signal::Platform("Kick".into(), json!({"viewers":0,"viewersAt":5})));
        assert_eq!(one("YouTube", "StatisticsUpdated", json!({"concurrentViewers":"12"})), Signal::Platform("YouTube".into(), json!({"viewers":12,"viewersAt":5,"live":true})));
        assert!(read("YouTube", "StatisticsUpdated", &json!({}), 0).is_empty());
    }
}
