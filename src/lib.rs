use serde::Deserialize;
use worker::*;

#[derive(Deserialize)]
struct TgUpdate {
    message: Option<TgMessage>,
}

#[derive(Deserialize)]
struct TgMessage {
    chat: TgChat,
    text: Option<String>,
}

#[derive(Deserialize)]
struct TgChat {
    id: i64,
}

#[derive(Deserialize)]
struct TmdbSearchResponse {
    results: Vec<TmdbItem>,
}

#[derive(Deserialize)]
struct TmdbItem {
    title: Option<String>,
    name: Option<String>,
    media_type: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    vote_average: Option<f64>,
    overview: Option<String>,
}

#[event(fetch)]
async fn main(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    if req.method() != Method::Post {
        return Response::ok("Kino & Serial Bot Worker aktivdir.");
    }

    let bot_token = env.secret("BOT_TOKEN")?.to_string();
    let tmdb_key = env.secret("TMDB_API_KEY")?.to_string();

    let update: TgUpdate = match req.json().await {
        Ok(u) => u,
        Err(_) => return Response::ok("ok"),
    };

    if let Some(msg) = update.message {
        let chat_id = msg.chat.id;
        let text = msg.text.unwrap_or_default().trim().to_string();

        let reply = if text.is_empty() || text == "/start" || text == "/help" {
            "🎬 Kino və Serial Məlumat Botuna xoş gəldin!\n\nBir film və ya serial adı yaz (məsələn: *Inception* və ya *Dark*) — reytinqini, ilini və qısa məzmununu gətirim."
                .to_string()
        } else {
            search_tmdb(&text, &tmdb_key).await
        };

        send_telegram_message(&bot_token, chat_id, &reply).await?;
    }

    Response::ok("ok")
}

async fn search_tmdb(query: &str, api_key: &str) -> String {
    let encoded: String = urlencoding::encode(query).into_owned();
    let url = format!(
        "https://api.themoviedb.org/3/search/multi?api_key={}&query={}&language=az-AZ",
        api_key, encoded
    );

    let client = reqwest::Client::new();
    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(_) => return "⚠️ TMDB sorğusunda xəta baş verdi.".to_string(),
    };

    let data: TmdbSearchResponse = match resp.json().await {
        Ok(d) => d,
        Err(_) => return "⚠️ Cavab oxuna bilmədi.".to_string(),
    };

    let items: Vec<&TmdbItem> = data
        .results
        .iter()
        .filter(|m| matches!(m.media_type.as_deref(), Some("movie") | Some("tv")))
        .take(3)
        .collect();

    if items.is_empty() {
        return format!("🔍 **{}** üzrə film və ya serial tapılmadı.", query);
    }

    let mut out = format!("🔎 **{}** üçün nəticələr:\n\n", query);
    for item in items {
        let title = item
            .title
            .as_deref()
            .or(item.name.as_deref())
            .unwrap_or("Adsız");
        let kind = match item.media_type.as_deref() {
            Some("tv") => "Serial",
            _ => "Film",
        };
        let year = item
            .release_date
            .as_deref()
            .or(item.first_air_date.as_deref())
            .and_then(|d| d.split('-').next())
            .unwrap_or("—");
        let rating = item
            .vote_average
            .map(|r| format!("{:.1}", r))
            .unwrap_or_else(|| "—".to_string());
        let overview = item
            .overview
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Qısa məzmun yoxdur.");
        let short_overview: String = overview.chars().take(180).collect();

        out.push_str(&format!(
            "• *{}* ({}, {}) — ⭐ {}\n  {}\n\n",
            title, kind, year, rating, short_overview
        ));
    }

    out
}

async fn send_telegram_message(token: &str, chat_id: i64, text: &str) -> Result<()> {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    let payload = serde_json::json!({
        "chat_id": chat_id,
        "text": text,
        "parse_mode": "Markdown"
    });

    let client = reqwest::Client::new();
    let _ = client.post(&url).json(&payload).send().await;
    Ok(())
}
