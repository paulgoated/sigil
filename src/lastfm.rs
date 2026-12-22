//! Last.fm scrobbling with the user's own API key, like Riff.

use crate::net;

const API: &str = "https://ws.audioscrobbler.com/2.0/";

pub struct Creds {
    pub api_key: String,
    pub secret: String,
    pub session: String,
}

fn signed(params: &mut Vec<(String, String)>, secret: &str) {
    params.sort();
    let mut base = String::new();
    for (k, v) in params.iter() {
        base.push_str(k);
        base.push_str(v);
    }
    base.push_str(secret);
    params.push(("api_sig".into(), format!("{:x}", md5::compute(base))));
    params.push(("format".into(), "json".into()));
}

fn call(mut params: Vec<(String, String)>, secret: &str) -> Result<serde_json::Value, String> {
    signed(&mut params, secret);
    let form: Vec<(&str, &str)> = params.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let v = net::post_form(API, &form)?;
    if let Some(msg) = v["message"].as_str().filter(|_| v["error"].is_number()) {
        return Err(msg.to_string());
    }
    Ok(v)
}

/// Logs in with username and password; returns (username, session key).
/// The password is only sent to Last.fm, never stored.
pub fn login(api_key: &str, secret: &str, user: &str, password: &str) -> Result<(String, String), String> {
    let v = call(
        vec![
            ("method".into(), "auth.getMobileSession".into()),
            ("api_key".into(), api_key.into()),
            ("username".into(), user.into()),
            ("password".into(), password.into()),
        ],
        secret,
    )?;
    let key = v.pointer("/session/key").and_then(|k| k.as_str()).ok_or("Last.fm did not return a session")?;
    let name = v.pointer("/session/name").and_then(|k| k.as_str()).unwrap_or(user);
    Ok((name.to_string(), key.to_string()))
}

fn track_params(method: &str, c: &Creds, artist: &str, title: &str, album: &str, duration: Option<f32>) -> Vec<(String, String)> {
    let mut p = vec![
        ("method".to_string(), method.to_string()),
        ("api_key".into(), c.api_key.clone()),
        ("sk".into(), c.session.clone()),
        ("artist".into(), artist.into()),
        ("track".into(), title.into()),
    ];
    if !album.is_empty() {
        p.push(("album".into(), album.into()));
    }
    if let Some(d) = duration {
        p.push(("duration".into(), (d as u32).to_string()));
    }
    p
}

pub fn now_playing(c: &Creds, artist: &str, title: &str, album: &str, duration: Option<f32>) -> Result<(), String> {
    call(track_params("track.updateNowPlaying", c, artist, title, album, duration), &c.secret).map(|_| ())
}

pub fn scrobble(c: &Creds, artist: &str, title: &str, album: &str, duration: Option<f32>, started: i64) -> Result<(), String> {
    let mut p = track_params("track.scrobble", c, artist, title, album, duration);
    p.push(("timestamp".into(), started.to_string()));
    call(p, &c.secret).map(|_| ())
}
