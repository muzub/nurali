use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde_json::json;

use crate::dto::shortlinks::PublicLinkDto;
use crate::http::handlers::shortlink_support;
use crate::services::shortlinks as shortlink_service;
use crate::support::AppError;

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("shortlink-follow:{}", request.ip()), 300).await?;
    let dto = shortlink_service::load_public_link(&slug).await?;
    let context = shortlink_support::traffic_context(&request);
    let incoming = shortlink_support::query_pairs(&request);

    let show_interstitial = dto.available && (dto.redirect_mode != "instant" || dto.protected || dto.open_in_new_tab);
    if !show_interstitial {
        let result = match shortlink_service::resolve_link(&slug, None, &incoming, &context).await {
            Ok(result) => result,
            Err(error) => return Err(error.into()),
        };
        let status = if result.fallback { 302 } else { dto.status_code };
        let status = StatusCode::from_u16(status as u16).unwrap_or(StatusCode::FOUND);
        let redirect = Redirect::to(result.target_url)
            .status(status)
            .with_header("cache-control", "no-store");
        return Ok(redirect.into_response());
    }

    if dto.available {
        shortlink_service::record_view(&slug, &context).await?;
    }
    let html = render_interstitial(&dto, &slug);
    Ok(Response::new(html)
        .with_header("content-type", "text/html; charset=utf-8")
        .with_header("cache-control", "no-store"))
}

fn render_interstitial(dto: &PublicLinkDto, slug: &str) -> String {
    let theme = match dto.theme_color.trim() {
        "feb-gold" => "feb-gold",
        "ocean-blue" => "ocean-blue",
        "emerald" => "emerald",
        "violet" => "violet",
        _ => "feb-slate",
    };
    let display_title = if dto.custom_title.trim().is_empty() {
        dto.title.clone()
    } else {
        dto.custom_title.clone()
    };
    let button_label = if dto.button_label.trim().is_empty() {
        "Continue".to_owned()
    } else {
        dto.button_label.clone()
    };
    let escaped_title = escape_html(&display_title);
    let escaped_button = escape_html(&button_label);
    let og_title = if dto.og_title.trim().is_empty() {
        display_title.clone()
    } else {
        dto.og_title.clone()
    };
    let og_desc = if dto.og_desc.trim().is_empty() {
        dto.description.clone()
    } else {
        dto.og_desc.clone()
    };
    let message_html = if dto.custom_message.trim().is_empty() {
        String::new()
    } else {
        format!("<p class=\"message\">{}</p>", escape_html(&dto.custom_message))
    };
    let notice_html = if dto.notice_text.trim().is_empty() {
        String::new()
    } else {
        format!("<p class=\"notice\">{}</p>", escape_html(&dto.notice_text))
    };
    let branding_html = if dto.show_branding {
        "<footer class=\"branding\">Powered by Nuralink</footer>".to_owned()
    } else {
        String::new()
    };
    let config = json!({
        "slug": slug,
        "mode": dto.redirect_mode,
        "delaySeconds": dto.delay_seconds,
        "protected": dto.protected,
        "openInNewTab": dto.open_in_new_tab,
    });
    let config_json = json_for_script(&config);
    let nonce_attribute = laravel::view::csp_nonce()
        .map(|nonce| format!(" nonce=\"{}\"", escape_html(&nonce)))
        .unwrap_or_default();

    INTERSTITIAL_TEMPLATE
        .replace("__SCRIPT_NONCE__", &nonce_attribute)
        .replace("__THEME__", theme)
        .replace("__DISPLAY_TITLE__", &escaped_title)
        .replace("__OG_TITLE__", &escape_html(&og_title))
        .replace("__OG_DESC__", &escape_html(&og_desc))
        .replace("__MESSAGE_HTML__", &message_html)
        .replace("__BUTTON_LABEL__", &escaped_button)
        .replace("__DELAY__", &dto.delay_seconds.to_string())
        .replace("__NOTICE_HTML__", &notice_html)
        .replace("__BRANDING_HTML__", &branding_html)
        .replace("__CONFIG_JSON__", &config_json)
}

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn json_for_script(value: &serde_json::Value) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "{}".to_owned())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

const INTERSTITIAL_TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__DISPLAY_TITLE__</title>
<meta property="og:title" content="__OG_TITLE__">
<meta property="og:description" content="__OG_DESC__">
<style>
*{box-sizing:border-box}
html,body{margin:0;padding:0;min-height:100%;font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
body{min-height:100vh;display:flex;align-items:center;justify-content:center;padding:24px;background:#0f172a;color:#0f172a}
body.theme-feb-slate{background:linear-gradient(135deg,#0f172a,#334155)}
body.theme-feb-gold{background:linear-gradient(135deg,#78350f,#b45309)}
body.theme-ocean-blue{background:linear-gradient(135deg,#0c4a6e,#1d4ed8)}
body.theme-emerald{background:linear-gradient(135deg,#064e3b,#047857)}
body.theme-violet{background:linear-gradient(135deg,#4c1d95,#6d28d9)}
.card{width:100%;max-width:480px;background:#fff;border-radius:20px;padding:32px;box-shadow:0 24px 60px rgba(0,0,0,.28);text-align:center}
h1{margin:0 0 12px;font-size:1.5rem;line-height:1.25;word-break:break-word}
.message{margin:0 0 18px;color:#334155;line-height:1.55;white-space:pre-wrap;word-break:break-word}
.notice{margin:18px 0 0;padding:12px 14px;border-radius:12px;background:#f1f5f9;color:#475569;font-size:.9rem;line-height:1.45;white-space:pre-wrap;word-break:break-word}
.panel{margin-top:18px}
.row{display:flex;gap:10px;justify-content:center;flex-wrap:wrap}
button{appearance:none;border:0;border-radius:12px;padding:12px 20px;font-size:1rem;font-weight:600;cursor:pointer;background:#10b981;color:#fff}
button:hover{filter:brightness(.96)}
button:disabled{opacity:.6;cursor:default}
#pause-btn{background:#e2e8f0;color:#0f172a}
input[type=password]{width:100%;padding:12px 14px;border:1px solid #cbd5e1;border-radius:12px;font-size:1rem;margin-bottom:10px}
#countdown{font-size:2.5rem;font-weight:700;margin:8px 0 14px;color:#0f766e}
.error{margin:14px 0 0;padding:10px 12px;border-radius:10px;background:#fef2f2;color:#b91c1c;font-size:.92rem;word-break:break-word}
.loading{margin:14px 0 0;color:#475569;font-size:.92rem}
.branding{margin:22px 0 0;font-size:.8rem;color:#94a3b8}
</style>
</head>
<body class="theme-__THEME__">
<main class="card">
<h1>__DISPLAY_TITLE__</h1>
__MESSAGE_HTML__
<div id="gate" class="panel" hidden>
<input id="password" type="password" placeholder="Password" autocomplete="off" aria-label="Password">
<button type="button" id="unlock-btn">Unlock</button>
</div>
<div id="timer-panel" class="panel" hidden>
<div id="countdown" aria-live="polite">__DELAY__</div>
<div class="row">
<button type="button" id="pause-btn">Pause</button>
<button type="button" id="skip-btn">__BUTTON_LABEL__</button>
</div>
</div>
<div id="manual-panel" class="panel" hidden>
<button type="button" id="continue-btn">__BUTTON_LABEL__</button>
</div>
<p id="error" class="error" role="alert" hidden></p>
<p id="loading" class="loading" hidden>Redirecting&hellip;</p>
__NOTICE_HTML__
__BRANDING_HTML__
</main>
<script__SCRIPT_NONCE__>
(function () {
  "use strict";
  var CONFIG = __CONFIG_JSON__;
  var gate = document.getElementById("gate");
  var passwordInput = document.getElementById("password");
  var unlockBtn = document.getElementById("unlock-btn");
  var timerPanel = document.getElementById("timer-panel");
  var countdown = document.getElementById("countdown");
  var pauseBtn = document.getElementById("pause-btn");
  var skipBtn = document.getElementById("skip-btn");
  var manualPanel = document.getElementById("manual-panel");
  var continueBtn = document.getElementById("continue-btn");
  var errorEl = document.getElementById("error");
  var loadingEl = document.getElementById("loading");
  var busy = false;
  var finished = false;
  var paused = false;
  var remaining = CONFIG.delaySeconds > 0 ? CONFIG.delaySeconds : 5;
  var timer = null;
  var resolveUrl = "/api/v1/public/links/" + encodeURIComponent(CONFIG.slug) + "/resolve" + window.location.search;
  function clearError() { errorEl.hidden = true; errorEl.textContent = ""; }
  function setError(message) { errorEl.textContent = message || "Unable to resolve this link."; errorEl.hidden = false; }
  function updateTimerText() { countdown.textContent = String(remaining > 0 ? remaining : 0); }
  function stopTimer() { if (timer !== null) { window.clearInterval(timer); timer = null; } }
  function startTimer() {
    if (timer !== null || paused || busy || finished) { return; }
    timer = window.setInterval(function () {
      if (paused || busy || finished) { return; }
      remaining -= 1;
      updateTimerText();
      if (remaining <= 0) { stopTimer(); follow(null); }
    }, 1000);
  }
  function updatePauseButton() { if (pauseBtn) { pauseBtn.textContent = paused ? "Resume" : "Pause"; } }
  function navigate(url) {
    if (CONFIG.openInNewTab) {
      var opened = window.open(url, "_blank", "noopener");
      if (opened) { try { opened.opener = null; } catch (error) {} } else { window.location.href = url; }
    } else {
      window.location.replace(url);
    }
  }
  function follow(password) {
    if (busy || finished) { return; }
    busy = true;
    clearError();
    stopTimer();
    loadingEl.hidden = false;
    var payload = {};
    if (password !== null && password !== undefined && password !== "") { payload.password = password; }
    window.fetch(resolveUrl, {
      method: "POST",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json", "Accept": "application/json" },
      body: JSON.stringify(payload)
    }).then(function (response) {
      return response.json().catch(function () { return {}; }).then(function (data) {
        if (!response.ok) {
          throw new Error((data && data.message) ? data.message : "Unable to resolve this link.");
        }
        return data;
      });
    }).then(function (data) {
      if (!data || !data.target_url) { throw new Error("Unable to resolve this link."); }
      finished = true;
      navigate(data.target_url);
    }).catch(function (error) {
      busy = false;
      paused = true;
      loadingEl.hidden = true;
      updatePauseButton();
      setError(error && error.message ? error.message : "Unable to resolve this link.");
    });
  }
  if (CONFIG.protected) {
    gate.hidden = false;
    if (passwordInput) { passwordInput.focus(); }
    unlockBtn.addEventListener("click", function () {
      clearError();
      var value = passwordInput ? passwordInput.value : "";
      if (!value || value.trim() === "") { setError("Enter the link password."); return; }
      follow(value);
    });
    if (passwordInput) {
      passwordInput.addEventListener("keydown", function (event) {
        if (event.key === "Enter") { event.preventDefault(); unlockBtn.click(); }
      });
    }
  } else if (CONFIG.mode === "instant") {
    follow(null);
  } else if (CONFIG.mode === "timer") {
    timerPanel.hidden = false;
    updateTimerText();
    pauseBtn.addEventListener("click", function () {
      paused = !paused;
      updatePauseButton();
      if (!paused) { startTimer(); }
    });
    skipBtn.addEventListener("click", function () { remaining = 0; updateTimerText(); follow(null); });
    startTimer();
  } else {
    manualPanel.hidden = false;
    continueBtn.addEventListener("click", function () { follow(null); });
  }
})();
</script>
</body>
</html>
"##;

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    let outcome = rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await?;
    if outcome.is_err() {
        return Err(AppError::RateLimited);
    }
    Ok(())
}
