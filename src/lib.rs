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
struct TvMazeSearchItem {
    show: TvMazeShow,
}

#[derive(Deserialize)]
struct TvMazeShow {
    name: String,
    premiered: Option<String>,
    status: Option<String>,
    genres: Option<Vec<String>>,
    rating: Option<TvMazeRating>,
    summary: Option<String>,
}

#[derive(Deserialize)]
struct TvMazeRating {
    average: Option<f64>,
}

#[event(fetch)]
async fn main(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    if req.method() != Method::Post {
        return Response::ok("TVMaze Serial Bot Worker aktivdir.");
    }

    let bot_token = env.secret("BOT_TOKEN")?.to_string();

    let update: TgUpdate = match req.json().await {
        Ok(u) => u,
        Err(_) => return Response::ok("ok"),
    };

    if let Some(msg) = update.message {
        let chat_id = msg.chat.id;
        let text = msg.text.unwrap_or_default().trim().to_string();

        let reply = if text.is_empty() || text == "/start" || text == "/help" {
            "📺 *Serial Məlumat Botuna* xoş gəldin!\n\nBir serial adı yaz (məsələn: *Dark*, *Breaking Bad*, *Severance*) — reytinqini, ilini, statusunu və qısa məzmununu gətirim."
                .to_string()
        } else {
            search_tvmaze(&text).await
        };

        send_telegram_message(&bot_token, chat_id, &reply).await?;
    }

    Response::ok("ok")
}

async fn search_tvmaze(query: &str) -> String {
    let encoded: String = urlencoding::encode(query).into_owned();
    let url = format!("https://api.tvmaze.com/search/shows?q={}", encoded);

    let client = reqwest::Client::new();
    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(_) => return "⚠️ TVMaze sorğusunda xəta baş verdi.".to_string(),
    };

    let results: Vec<TvMazeSearchItem> = match resp.json().await {
        Ok(d) => d,
        Err(_) => return "⚠️ TVMaze cavabı oxuna bilmədi.".to_string(),
    };

    if results.is_empty() {
        return format!("🔍 *{}* üzrə serial tapılmadı.", query);
    }

    let mut out = format!("📺 *{}* üçün nəticələr:\n\n", query);
    for item in results.into_iter().take(3) {
        let show = item.show;
        let year = show
            .premiered
            .as_deref()
            .and_then(|d| d.split('-').next())
            .unwrap_or("—");
        let rating = show
            .rating
            .and_then(|r| r.average)
            .map(|v| format!("{:.1}", v))
            .unwrap_or_else(|| "—".to_string());
        let status = show.status.as_deref().unwrap_or("—");
        let genres = show
            .genres
            .filter(|g| !g.is_empty())
            .map(|g| g.join(", "))
            .unwrap_or_else(|| "—".to_string());

        let clean_summary = strip_html_tags(show.summary.as_deref().unwrap_or("Məlumat yoxdur."));
        let short_summary: String = clean_summary.chars().take(180).collect();

        out.push_str(&format!(
            "• *{}* ({}) — ⭐ {} | {}\n  Janr: {}\n  {}\n\n",
            show.name, year, rating, status, genres, short_summary
        ));
    }

    out
}

fn strip_html_tags(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut inside_tag = false;

    for ch in input.chars() {
        match ch {
            '<' => inside_tag = true,
            '>' => inside_tag = false,
            _ if !inside_tag => result.push(ch),
            _ => {}
        }
    }

    result
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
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
